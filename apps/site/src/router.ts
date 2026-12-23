import { createRouter } from '@solidjs/router'
import { EventPage } from './pages/event'
import { FindPage } from './pages/find'
import { ReturnPage } from './pages/return'
import { RunPage } from './pages/run'

export const Router = createRouter({
  routes: [
    { path: '/', component: FindPage },
    { path: '/run', component: ReturnPage },
    { path: '/run/:id', component: RunPage },
    { path: '*any', component: EventPage },
  ],
})
