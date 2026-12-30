const template = document.querySelector('#channel')
const dialog = document.querySelector('dialog')
document.querySelector('.screenshot').addEventListener('click', event => {
  if (!dialog.showModal || event.ctrlKey || event.metaKey || event.shiftKey) return
  event.preventDefault()
  dialog.showModal()
})
dialog.addEventListener('click', event => {
  if (event.target === dialog) dialog.close()
})
const levels = { Musik: 73, Chat: 41, Spiel: 86, Master: 57 }

for (const [name, level] of Object.entries(levels)) {
  const channel = template.content.cloneNode(true)
  const label = channel.querySelector('label')
  const slider = channel.querySelector('input')
  const output = channel.querySelector('output')
  const mute = channel.querySelector('button')
  slider.id = label.htmlFor = 'volume-' + name
  label.textContent = name
  output.setAttribute('for', slider.id)
  slider.value = level
  mute.setAttribute('aria-label', name + ' stummschalten')
  function render() {
    const muted = mute.getAttribute('aria-pressed') === 'true'
    const volume = slider.value + '%'
    slider.setAttribute('aria-valuetext', volume)
    slider.style.setProperty('--level', volume)
    output.value = muted ? 'Aus' : volume
  }
  slider.addEventListener('input', render)
  mute.addEventListener('click', () => {
    mute.setAttribute('aria-pressed', mute.getAttribute('aria-pressed') !== 'true')
    render()
  })
  render()
  template.before(channel)
}
