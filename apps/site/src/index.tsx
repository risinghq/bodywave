import '@fontsource/ibm-plex-sans/400.css'
import '@fontsource/ibm-plex-sans/600.css'
import { render } from '@solidjs/web'
import { Router } from './router'
import { Sidebar } from './sidebar'
import './styles.css'

render(
  () => (
    <Router>
      {(props) => (
        <div class="app">
          <Sidebar />
          <main>{props.children}</main>
        </div>
      )}
    </Router>
  ),
  document.getElementById('root')!,
)
