export type Explained = {
  message: string
  /** The error as the engine reported it. */
  detail: string
  /** Whether the same request may work if it is sent again. */
  retry: boolean
  signIn?: 'Sign in with EarthScope' | 'Sign in again'
}

/** The services the engine calls, by the host in the failing request's URL. */
const SERVICES = [
  ['usgs.gov', 'USGS'],
  ['gmrt.org', 'GMRT, which gives the ground elevation,'],
  ['earthscope.org', 'EarthScope'],
] as const

/** The next 00:00 UTC, when EarthScope's daily allowance renews, in the
 * reader's own clock. */
function renewal(now: Date): string {
  const next = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1)
  return new Date(next).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
}

/** Turns an engine error into a cause and a way forward. An error it does not
 * know passes through unchanged. */
export function explain(detail: string, now = new Date()): Explained {
  const known = (message: string, retry = true, signIn?: Explained['signIn']): Explained => ({
    message,
    detail,
    retry,
    signIn,
  })
  if (detail.includes('limit for downloads without a login')) {
    return known(
      `EarthScope's daily download limit for your network address is used up. Sign in to carry on now, or try again after ${renewal(now)} your time.`,
      false,
      'Sign in with EarthScope',
    )
  }
  if (/EarthScope refused the download \(\d+\) with this login/.test(detail)) {
    return known(
      'EarthScope refused the download. Sign in again, or sign out and run without an account.',
      false,
      'Sign in again',
    )
  }
  if (detail.includes('EarthScope refused the download')) {
    return known('EarthScope refused the download. Try again later.')
  }
  if (detail.includes('USGS lists no event')) {
    return known('USGS has no event with this id. Search the catalogue and open one from the list.', false)
  }
  const service = SERVICES.find(([host]) => detail.includes(host))?.[1] ?? 'The data service'
  if (/http status: 429/.test(detail)) {
    return known(`${service} is getting too many requests. Wait a minute and try again.`)
  }
  if (/http status: 5\d\d/.test(detail)) {
    return known(`${service} is not working right now. Try again in a few minutes.`)
  }
  // A gateway that answers for a service that is down leaves out the CORS
  // header, so the browser reports an outage as a lost connection.
  if (/failed to fetch|networkerror|load failed|blocked or lost the request/i.test(detail)) {
    return known(
      `${service} did not answer. It may be down, or your connection may have dropped. Try again in a few minutes.`,
    )
  }
  return known(detail)
}
