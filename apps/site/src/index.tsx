import '@fontsource-variable/inter/wght.css'
import '@fontsource/ibm-plex-mono/400.css'
import { render } from '@solidjs/web'
import { Bar, Sidebar } from './bar'
import { Router } from './router'
import './styles.css'

render(
  () => (
    <Router>
      {(props) => (
        <div class="app">
          <a class="skip" href="#content">
            Skip to content
          </a>
          <Bar />
          <Sidebar />
          <main id="content" tabindex="-1">
            {props.children}
          </main>
        </div>
      )}
    </Router>
  ),
  document.getElementById('root')!,
)
