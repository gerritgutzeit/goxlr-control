using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Text.Json;
using System.Text.Json.Nodes;
using GoXlrControl.Config;

namespace Studio;

public sealed class Configuration
{
    public AppSettings Settings { get; set; } = new();
    public List<ControllerProfile> Profiles { get; set; } = [];
    [System.Text.Json.Serialization.JsonIgnore]
    public ControllerProfile Current => Profiles.First(x => x.Id == Settings.ActiveProfileId);
    public Configuration Copy() => JsonSerializer.Deserialize<Configuration>(JsonSerializer.Serialize(this, Client.Json), Client.Json)!;
}

public sealed class Client(bool simulation) : IDisposable
{
    public static readonly JsonSerializerOptions Json = new(JsonConfig.Options) { WriteIndented = false };
    readonly SemaphoreSlim gate = new(1);
    NamedPipeClientStream? pipe;
    public async Task<JsonNode> Call(object message)
    {
        await gate.WaitAsync();
        try
        {
            using var timeout = new CancellationTokenSource(4500);
            var ct = timeout.Token;
            if (pipe?.IsConnected != true)
            {
                pipe?.Dispose();
                pipe = new NamedPipeClientStream(".", $"GoXlrControlStudio.v1.{Process.GetCurrentProcess().SessionId}.{simulation.ToString().ToLowerInvariant()}",
                    PipeDirection.InOut, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
                await pipe.ConnectAsync(3000, ct);
            }
            byte[] data = JsonSerializer.SerializeToUtf8Bytes(message, Json);
            if (data.Length > 4194304) throw new InvalidDataException("Profil zu groß");
            await pipe.WriteAsync(BitConverter.GetBytes(data.Length), ct);
            await pipe.WriteAsync(data, ct);
            var header = new byte[4];
            await pipe.ReadExactlyAsync(header, ct);
            int length = BitConverter.ToInt32(header);
            if (length is < 2 or > 8388608) throw new InvalidDataException();
            byte[] body = new byte[length];
            await pipe.ReadExactlyAsync(body, ct);
            var result = JsonNode.Parse(body)!;
            if (result["error"] is { } error) throw new InvalidOperationException(error.ToString());
            if ((int?)result["version"] != 1) throw new InvalidDataException("Inkompatibler Controller");
            return result;
        }
        catch (InvalidOperationException) { throw; }
        catch { pipe?.Dispose(); pipe = null; throw; }
        finally { gate.Release(); }
    }
    public void Dispose() => pipe?.Dispose();
}
