# Release-Prozess

## Primärweg: Velopack + GitHub Actions

1. Den aktuellen Stand der beiden Prozesse nach [STUDIO.md](../STUDIO.md) testen.
2. Die nächste stabile Version als Tag wählen. Der Workflow übernimmt die Version für Editor und Velopack.
3. Geprüfte Änderungen committen und genau diesen Tag übertragen.

```powershell
git commit -m "release: v0.4.0"
git tag v0.4.0
git push --atomic origin HEAD:main refs/tags/v0.4.0
```

4. Workflow **Release** baut self-contained win-x64, packt mit Velopack (`vpk`) und lädt Assets auf die GitHub Release.
5. Nutzer laden die **Setup.exe** aus den Release-Assets.
6. Installierte Apps prüfen beim Start Releases; bei neuer Version erscheint der Button **Update**.

Nur stabile Tags im Format `vX.Y.Z` verwenden. Der Updater ignoriert Vorabversionen.

## Lokal packen (ohne CI)

```powershell
dotnet test GoXlrControl.sln -c Release
.\packaging\build-studio.ps1 -Version 0.4.0
.\packaging\pack-studio.ps1 -Version 0.4.0
```

Lokale Ausgabe unter `artifacts/preview/`. Der Workflow prüft das portable Paket sowie Version, Paket-ID und SHA-256 des Vollpakets in `releases.win.json`.

`vpk` einmalig: `dotnet tool install -g vpk --version 1.2.158`

## Legacy: Inno Setup (ohne Auto-Update)

Nach `.\packaging\publish.ps1` optional Inno Setup 6 mit `packaging/GoXlrControlStudio.iss` → `artifacts/installer/`.
Nur für manuelle Installer ohne Velopack-Updater.

## Checkliste

- [ ] Tests grün
- [ ] `<Version>` und Tag `vX.Y.Z` identisch
- [ ] Release-Assets enthalten Setup.exe + RELEASES / assets Manifest
- [ ] Hardware-Protokoll aktualisiert (falls Geräte-Release)
- [ ] README Known Limitations aktuell
- [ ] Utility-Version in docs/research erwähnt
- [ ] Keine Secrets in Diagnostic-Samples
