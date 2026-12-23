import type { Auth0Client } from '@auth0/auth0-spa-js'
import { createSignal } from 'solid-js'

export type Back = { event: string; text: string }

export type Problem = 'ended' | 'unreachable' | 'unfinished' | 'unopened' | 'kept'

type Account = 'in' | 'out' | null

const KEY = 'bodywave.earthscope'
const BACK = `${KEY}.back`

function stored(): Account {
  try {
    return localStorage.getItem(KEY) as Account
  } catch {
    return null
  }
}

const [account, setAccount] = createSignal<Account>(stored())

addEventListener('storage', () => setAccount(stored()))

function remember(next: Account) {
  if (next) localStorage.setItem(KEY, next)
  else localStorage.removeItem(KEY)
  setAccount(next)
}

export const signedIn = () => account() === 'in'

let client: Promise<Auth0Client> | undefined

function load(): Promise<Auth0Client> {
  client ??= import('@auth0/auth0-spa-js')
    .then(
      ({ Auth0Client }) =>
        new Auth0Client({
          domain: 'login.earthscope.org',
          clientId: 'tpc_fx7yvdW7VXRcAU2HxPTWyR',
          authorizationParams: {
            audience: 'https://api.earthscope.org',
            redirect_uri: `${location.origin}/run`,
          },
          useRefreshTokens: true,
          cacheLocation: 'localstorage',
        }),
    )
    .catch((e) => {
      client = undefined
      throw e
    })
  return client
}

export async function signIn(back: Back) {
  const auth = await load()
  sessionStorage.setItem(BACK, JSON.stringify(back))
  await auth.loginWithRedirect({
    authorizationParams: account() === 'out' ? { prompt: 'login' } : {},
  })
}

export async function finishSignIn(url: string): Promise<{ back?: Back; problem?: Problem }> {
  let back: Back | undefined
  let problem: Problem | undefined
  try {
    back = JSON.parse(sessionStorage.getItem(BACK) ?? 'null') ?? undefined
    const auth = await load()
    await auth.handleRedirectCallback(url)
    remember('in')
  } catch {
    problem = 'unfinished'
  }
  if (back) sessionStorage.removeItem(BACK)
  return { back, problem }
}

export async function freshToken(): Promise<{ token?: string; problem?: Problem }> {
  if (!signedIn()) return {}
  try {
    const auth = await load()
    const token = await auth.getTokenSilently({ cacheMode: 'off' })
    return token ? { token } : { problem: 'unreachable' }
  } catch (e) {
    const code = (e as { error?: string }).error
    if (code !== 'invalid_grant' && code !== 'missing_refresh_token') {
      return { problem: 'unreachable' }
    }
  }
  const auth = await load()
  await auth.logout({ openUrl: false })
  remember(null)
  return { problem: 'ended' }
}

export async function signOut() {
  const auth = await load()
  try {
    await auth.revokeRefreshToken()
  } catch (e) {
    console.info('EarthScope revoked the sign-in without a readable answer:', e)
  }
  await auth.logout({ openUrl: false })
  remember('out')
}
