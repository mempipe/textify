/** The text that `&amp;` or `&#35;` stands for, or itself when it stands for nothing. */
export function decodeEntity(reference: string) {
  const numeric = /^&#[xX]?([0-9a-fA-F]+);$/.exec(reference)
  if (numeric) {
    const code = parseInt(numeric[1], /^&#[xX]/.test(reference) ? 16 : 10)
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : '�'
  }
  // A textarea's content is text, so this decodes the name without parsing markup.
  const decoder = document.createElement('textarea')
  decoder.innerHTML = reference
  const decoded = decoder.value
  // HTML also decodes a legacy name at the start of an unknown one, as `&not` in `&notit;`, and
  // leaves the rest. CommonMark keeps the whole unknown reference literal.
  return decoded.length > 1 && reference.endsWith(decoded.slice(1)) ? reference : decoded
}

/** An address as CommonMark reads it: without `<…>`, and with escapes and entities decoded. */
export function destination(text: string) {
  const raw = text.startsWith('<') && text.endsWith('>') ? text.slice(1, -1) : text
  return raw.replace(
    /\\([!-/:-@[-`{-~])|&(?:#\d{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z][A-Za-z0-9]{1,31});/g,
    (match, escaped: string | undefined) => escaped ?? decodeEntity(match),
  )
}

/** An autolink's address. One without a scheme is an email address. */
export function autolinkAddress(text: string) {
  return /^[a-z][a-z0-9+.-]{1,31}:/i.test(text) ? text : `mailto:${text}`
}
