/** True for plain http to a host outside this machine or the local network. */
export function isExposedHttp(value: string) {
  let url: URL;
  try {
    url = new URL(value.trim());
  } catch {
    return false;
  }
  if (url.protocol !== 'http:') return false;
  const host = url.hostname.replace(/^\[|\]$/g, '');
  if (host === 'localhost' || host.endsWith('.localhost') || host.endsWith('.local') || host === '::1') return false;
  if (/^(fc|fd|fe80)[0-9a-f]*:/i.test(host)) return false;
  return !/^(127\.|10\.|192\.168\.|169\.254\.|172\.(1[6-9]|2\d|3[01])\.)(\d+\.)*\d+$/.test(host);
}
