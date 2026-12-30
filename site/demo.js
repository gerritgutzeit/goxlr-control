const template = document.querySelector('#channel')
// Keyboard actions always settle immediately, including Escape during a transition.
function usePointer() {
  delete document.documentElement.dataset.keyboard
}
document.addEventListener('keydown', () => {
  if (document.documentElement.hasAttribute('data-keyboard')) return
  document.documentElement.dataset.keyboard = ''
  document.addEventListener('pointermove', usePointer, { once: true })
  document.addEventListener('pointerdown', usePointer, { once: true, capture: true })
}, true)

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
  const rail = channel.querySelector('.rail')
  const carriage = channel.querySelector('.carriage')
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
    // Both the native thumb and the grip travel between the same two centers.
    rail.style.setProperty('--level', volume)
    carriage.style.transform = 'translateY(' + (100 - slider.valueAsNumber) + '%)'
    const text = muted ? 'Aus' : volume
    if (output.value !== text) output.value = text
  }
  slider.addEventListener('input', render)
  mute.addEventListener('click', () => {
    mute.setAttribute('aria-pressed', mute.getAttribute('aria-pressed') !== 'true')
    render()
  })
  render()
  template.before(channel)
}

// Enhance visible content once. Without JS or IntersectionObserver it stays readable.
if ('IntersectionObserver' in window) {
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  function playOnce(section, threshold) {
    const observer = new IntersectionObserver(entries => {
      if (!entries.some(entry => entry.isIntersecting && entry.intersectionRatio >= threshold)) return
      observer.disconnect()
      if (reduced.matches || document.documentElement.hasAttribute('data-keyboard')) return
      section.classList.add('play')
      const animations = section.getAnimations({ subtree: true })
      Promise.allSettled(animations.map(animation => animation.finished))
        .then(() => section.classList.remove('play'))
    }, { threshold })
    const interrupt = () => {
      observer.disconnect()
      section.classList.remove('play')
    }
    section.addEventListener('pointerdown', interrupt, { once: true })
    section.addEventListener('focusin', interrupt, { once: true })
    observer.observe(section)
  }
  playOnce(document.querySelector('.mixer'), .5)
  playOnce(document.querySelector('#einrichtung ol'), 0)
}
