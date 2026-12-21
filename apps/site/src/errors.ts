export type Explained = {
  /** What went wrong and what to do, for a person. */
  message: string
  /** The error as the engine reported it. */
  detail: string
}

/** The next 00:00 UTC, when EarthScope's daily allowance renews, in the
 * reader's own clock. */
function renewal(now: Date): string {
  const next = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1)
  return new Date(next).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
}

/** Turns an engine error into a cause and a way forward. An error it does not
 * know passes through unchanged. */
export function explain(detail: string, now = new Date()): Explained {
  const known = (message: string) => ({ message, detail })
  if (detail.includes('limit for downloads without a login')) {
    return known(
      `EarthScope's daily download limit for your network address is used up. It renews at ${renewal(now)} your time. Try again then.`,
    )
  }
  if (detail.includes('EarthScope refused the download')) {
    return known('EarthScope refused the download. Try again later.')
  }
  if (detail.includes('USGS lists no event')) {
    return known('USGS has no event with this id. Search the catalogue and open one from the list.')
  }
  if (/http status: 5\d\d/.test(detail)) {
    return known('The data service is having trouble. Try again in a few minutes.')
  }
  if (/failed to fetch|networkerror|load failed/i.test(detail)) {
    return known('The browser could not reach the data service. Check your connection and run it again.')
  }
  return known(detail)
}
