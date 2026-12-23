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

const repository = (path: string) => fileURLToPath(new URL(`../../${path}`, import.meta.url))

export default defineConfig({
  server: { port: 5173, strictPort: true },
  plugins: [
    solid(),
    events({
      worked: repository('events'),
      large: repository('catalogue'),
      usgs: repository('catalogue/usgs.json'),
    }),
    recentList,
  ],
})
