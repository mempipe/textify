/** What a wiki link's page resolves to. `pending` shows a link until the answer is known. */
export type WikiResolution =
  | {
      status: 'resolved'
      path: string
      /** What a card shows when the note is embedded. Without it, the card has only the path. */
      text?: string
      /** What to load when the file is an embedded image. */
      imageSrc?: string | null
    }
  | { status: 'missing' }
  | { status: 'pending' }

/**
 * What the application knows and the note doesn't: its pages, images and links. Each method answers
 * at once, from a cache if it has to fetch the answer. Call the editor's `refresh` when an answer
 * changes.
 */
export interface MarkdownHost {
  resolveWiki?(target: string): WikiResolution
  /**
   * What to load for the image at an address, `missing` when it has no file, or null to show its
   * Markdown. The editor loads no image that this doesn't return.
   */
  imageSource?(url: string): string | { status: 'missing' } | null
  /** Opens a wiki link that was clicked. */
  openWiki?(target: string, fragment: string | undefined): void
  /** Whether `openLink` opens this address. A click on any other link places the caret. */
  canOpenLink?(url: string): boolean
  /** Opens a link that was clicked. */
  openLink?(url: string): void
  /**
   * Draws `![[target#selector]]` in `element`, for any file but an image. Returns what removes it
   * again. Without this method, a card shows the file's path.
   */
  mountEmbed?(target: string, selector: string | undefined, element: HTMLElement): () => void
}

/** A file that `fileListHost` finds. */
export interface HostFile {
  path: string
  /** The address of an image, on the page's own origin. */
  url?: string
  /** What a card shows when the note is embedded. */
  text?: string
}

/**
 * A host with a fixed list of files, for a demo or a test. It shows only images on the page's own
 * origin, so it never loads anything from elsewhere.
 */
export function fileListHost(
  files: readonly HostFile[],
  openWiki?: MarkdownHost['openWiki'],
): MarkdownHost {
  return {
    resolveWiki(target) {
      const file = find(files, target)
      if (!file) return { status: 'missing' }
      return {
        status: 'resolved',
        path: file.path,
        text: file.text,
        imageSrc: file.url && sameOrigin(file.url) ? file.url : null,
      }
    },
    imageSource: (url) => (sameOrigin(url) ? url : null),
    openWiki,
  }
}

// A name without a folder matches in any folder, and one without an extension is a `.md` file.
function find(files: readonly HostFile[], target: string) {
  const path = target.replace(/^\.\//, '')
  const wanted = (/\.[^/]+$/.test(path) ? path : `${path}.md`).normalize('NFC').toLowerCase()
  return files.find((file) => {
    const candidate = file.path.normalize('NFC').toLowerCase()
    return target.includes('/') ? candidate === wanted : candidate.split('/').pop() === wanted
  })
}

// Asks the browser, because it reads `/\host` and `\\host` as another host.
function sameOrigin(url: string) {
  try {
    const origin = new URL(document.baseURI).origin
    return origin !== 'null' && new URL(url, document.baseURI).origin === origin
  } catch {
    return false
  }
}
