import { createRouter } from '@solidjs/router'
import { EventPage } from './pages/event'

export const Router = createRouter({
  routes: [{ path: '*any', component: EventPage }],
})
