import { fileURLToPath } from 'node:url'
import solid from '@solidjs/vite-plugin'
import { defineConfig, type Plugin } from 'vite'
import { events } from './events.ts'
import { RECENT, recent } from './src/usgs.ts'

/** Answers `RECENT` in development, as the Worker does on the site. */
const recentList: Plugin = {
  name: 'recent',
  configureServer(server) {
    server.middlewares.use(RECENT, async (_, out) => {
      const answer = await recent()
      out.statusCode = answer.status
      out.end(await answer.text())
    })
  },
}

export default defineConfig({
  plugins: [solid(), events(fileURLToPath(new URL('../../events', import.meta.url))), recentList],
})
