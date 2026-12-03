import { createRouter } from '@solidjs/router'
import { EventPage } from './pages/event'
import { Home } from './pages/home'
import { Missing } from './pages/missing'

export const Router = createRouter({
  routes: [
    { path: '/', component: Home },
    { path: '/:name', component: EventPage },
    { path: '*404', component: Missing },
  ],
})
