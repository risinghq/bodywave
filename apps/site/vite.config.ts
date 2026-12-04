import { fileURLToPath } from 'node:url'
import solid from '@solidjs/vite-plugin'
import { defineConfig } from 'vite'
import { events } from './events.ts'

export default defineConfig({
  plugins: [solid(), events(fileURLToPath(new URL('../../events', import.meta.url)))],
})
