import { createRouter } from '@solidjs/router'
import { EventPage } from './pages/event'
import { RunPage } from './pages/run'

export const Router = createRouter({
  routes: [
    { path: '/run', component: RunPage },
    { path: '/run/:id', component: RunPage },
    { path: '*any', component: EventPage },
  ],
})
