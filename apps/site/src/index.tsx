import '@fontsource/ibm-plex-sans/400.css'
import '@fontsource/ibm-plex-sans/600.css'
import '@fontsource/ibm-plex-mono/400.css'
import '@fontsource-variable/archivo/wdth.css'
import { render } from '@solidjs/web'
import { Bar } from './bar'
import { Router } from './router'
import './styles.css'

render(
  () => (
    <Router>
      {(props) => (
        <div class="app">
          <Bar />
          <main>{props.children}</main>
        </div>
      )}
    </Router>
  ),
  document.getElementById('root')!,
)
