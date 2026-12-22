import { createRouter } from '@solidjs/router'
import { EventPage } from './pages/event'
import { FindPage } from './pages/find'
import { RunPage } from './pages/run'

export const Router = createRouter({
  routes: [
    { path: '/', component: FindPage },
    { path: '/run', component: FindPage },
    { path: '/run/:id', component: RunPage },
    { path: '*any', component: EventPage },
  ],
})
