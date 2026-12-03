import { render } from '@solidjs/web'
import { Router } from './router'
import './styles.css'

render(
  () => (
    <Router>
      {(props) => (
        <>
          <header class="bar">
            <a class="brand" href="/">
              bodywave
            </a>
            <a href="https://github.com/risinghq/bodywave">Source</a>
          </header>
          <main>{props.children}</main>
        </>
      )}
    </Router>
  ),
  document.getElementById('root')!,
)
