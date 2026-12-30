import assert from 'node:assert/strict'
import { chromium } from 'playwright-core'

const browser = await chromium.launch({ channel: 'chrome' })
try {
  const page = await browser.newPage()
  const failures = []
  page.on('pageerror', error => failures.push(error.message))
  page.on('requestfailed', req => failures.push(req.url()))
  page.on('response', res => { if (res.status() >= 400) failures.push(res.url()) })
  const base = 'https://studio.test/goxlr-control/'
  if (!process.argv[2]) {
    // Serve only the static website, under the same subpath as GitHub Pages.
    const { fileURLToPath } = await import('node:url')
    await page.route(base + '**', route => {
      const name = route.request().url().slice(base.length) || 'index.html'
      if (!/^[\w-]+\.\w+$/.test(name)) return route.abort()
      return route.fulfill({ path: fileURLToPath(new URL('../../site/' + name, import.meta.url)) })
    })
  }
  await page.goto(process.argv[2] || base)
  await page.evaluate(() => document.fonts.ready)
  assert(await page.evaluate(() => [...document.fonts].some(font => font.family === 'Geist' && font.status === 'loaded')))
  assert.equal(await page.locator('h1').count(), 1)
  assert.equal(await page.getByRole('slider').count(), 4)
  const mixer = page.locator('.mixer')
  // Hold the first light pass mid-flight, then interrupt it like a visitor.
  const pause = await page.addStyleTag({ content: '.rail::before, .rail::after { animation-play-state: paused !important }' })
  await mixer.evaluate(el => el.scrollIntoView({ block: 'center' }))
  await page.waitForSelector('.mixer.play', { timeout: 3000 })
  await mixer.click({ position: { x: 5, y: 5 } })
  assert.equal(await mixer.evaluate(el => el.classList.contains('play')), false)
  await pause.evaluate(el => el.remove())
  for (const width of [320, 390, 768, 801, 1024, 1440, 1920]) {
    await page.setViewportSize({ width, height: 900 })
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'Overflow at ' + width)
  }
  for (const hash of await page.locator('a[href^="#"]').evaluateAll(links => links.map(a => a.hash))) {
    assert.equal(await page.locator(hash).count(), 1, hash)
  }
  const slider = page.getByRole('slider').first()
  const volume = Number(await slider.inputValue())
  await slider.press('ArrowUp')
  const output = page.locator('output').first()
  assert.equal(await output.innerText(), (volume + 1) + '%')
  const mute = page.getByRole('button', { name: 'Musik stummschalten' })
  await mute.click()
  assert.equal(await output.innerText(), 'Aus')
  await mute.click()
  assert.equal(await output.innerText(), (volume + 1) + '%')

  // The grip must match the value during a drag, even on a fast reversal.
  await slider.scrollIntoViewIfNeeded()
  const grip = page.locator('.grip').first()
  const bounds = await slider.boundingBox()
  const x = bounds.x + bounds.width / 2
  await page.mouse.move(x, bounds.y + 1)
  await page.mouse.down()
  assert.equal(await slider.inputValue(), '100')
  await page.mouse.move(x, bounds.y + bounds.height - 1)
  assert.equal(await slider.inputValue(), '0')
  const center = bounds.y + bounds.height / 2
  await page.mouse.move(x, center)
  const rect = await grip.boundingBox()
  assert(Math.abs(rect.y + rect.height / 2 - center) < 2)
  assert.equal(await output.innerText(), '50%')
  await page.mouse.up()

  await mute.dblclick()
  assert.equal(await output.innerText(), '50%')
  await mute.press('Space')
  assert.equal(await output.innerText(), 'Aus')
  assert.equal(await mute.evaluate(el => el.getAnimations().length), 0)
  await mute.press('Space')
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.mouse.move(x, center)
  await page.mouse.down()
  assert.equal(await grip.evaluate(el => getComputedStyle(el).transform), 'none')
  await page.mouse.up()
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await page.locator('.screenshot').click()
  assert(await page.locator('dialog').isVisible())
  await page.evaluate(() => Promise.all(Array.from(document.images, image => image.decode())))
  await page.keyboard.press('Escape')
  assert(!await page.locator('dialog').isVisible())
  await page.locator('summary').first().press('Enter')
  assert(await page.locator('details p').first().isVisible())
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.reload()
  await mixer.evaluate(el => el.scrollIntoView({ block: 'center' }))
  assert(await page.evaluate(() => document.getAnimations().every(a => a.animationName === 'fade-in')))
  assert.deepEqual(failures, [])
  console.log('Layout, anchors, images, demo, dialog and FAQ passed.')
} finally {
  await browser.close()
}
