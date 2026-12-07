/**
 * Fazelib i18n — lightweight, dependency-free localization.
 *
 * Usage in markup:
 *   <h1 data-i18n="nav.library">LIBRARY</h1>              → textContent
 *   <input data-i18n-ph="search.shelf" />                 → placeholder
 *   <button data-i18n-title="topbar.openFolder"></button> → title (tooltip)
 *   <p data-i18n-html="hero.libraryBlurb"></p>            → innerHTML (inline <code>/<strong>)
 *   <option data-i18n="...">                             → textContent
 *
 * Any value may contain {placeholders}; pass them with data-i18n-vars='{"n":3}'
 * or by calling t('key', { n: 3 }) from script.
 *
 * The chosen locale is remembered in localStorage and mirrored to the backend
 * state.json (reader.language) so the Rust side can localize its own messages.
 */

export const SUPPORTED_LOCALES = ['en', 'zh-CN'];

const LOCALES = {
  en: {
    'app.title': 'Fazelib v1.0',
    'common.go': 'GO',
    'common.run': 'RUN',
    'common.filters': 'Filters',
    'common.unknownAuthor': 'Unknown author',
    'common.untitled': 'Untitled',
    'common.book': 'book',

    'nav.aria': 'Main Navigation',
    'nav.library': 'LIBRARY',
    'nav.catalog': 'CATALOG',
    'nav.terminal': 'TERMINAL',
    'nav.reader': 'READER',
    'nav.setup': 'SETUP',
    'topbar.account': 'Z-Library Account',
    'topbar.openFolder': 'Open Library Folder',
    'topbar.quickInstall': 'Install & Create Desktop Shortcut',

    'status.checking': 'CHECKING...',
    'status.zlibMissing': 'ZLIB NOT INSTALLED',
    'status.signIn': 'SIGN IN',
    'status.offline': 'OFFLINE',
    'status.connected': 'CONNECTED',
    'status.left': '{n} left',

    'library.title': 'LIBRARY',
    'library.searchPh': 'SEARCH YOUR SHELF',
    'library.blurb': "Your cozy, streamlined reading sanctuary. Downloaded books and local imports live here—click any cover to open it straight inside Fazelib's built-in reader.",
    'library.tab.all': 'ALL BOOKS',
    'library.tab.reading': 'IN PROGRESS',
    'library.action.folder': 'FOLDER',
    'library.action.import': '+ IMPORT BOOKS',
    'library.pathLabel': 'Library: {path}',
    'library.countLabel': '{n} books',
    'library.dropzone': 'DROP E-BOOKS HERE TO ADD TO YOUR LIBRARY (.EPUB, .PDF, .MOBI, .AZW3, .FB2, .CBZ)',
    'library.empty.title': 'YOUR SHELF IS EMPTY',
    'library.empty.body': 'Search and download books in the <strong>Catalog</strong>, or click <strong>+ IMPORT BOOKS</strong> to add local EPUB/PDF/MOBI files.',
    'library.unread': 'Unread',
    'library.percentRead': '{pct}% read',
    'library.readNow': 'READ NOW',
    'library.deleteTitle': 'Delete file',
    'library.confirmDelete': 'Delete "{name}" from your library folder?',
    'library.deleted': 'Book deleted',
    'library.addedMany': 'Added {n} books to your Library!',
    'library.noSupported': 'No supported e-books found in dropped files (.epub, .pdf, .mobi, .azw3, .fb2, .cbz)',
    'library.importedMany': 'Imported {n} book(s)',

    'catalog.title': 'CATALOG',
    'catalog.searchPh': 'SEARCH TITLE, AUTHOR, OR ISBN...',
    'catalog.blurb': "Powered by <code>heartleo/zlib</code> &amp; <code>meurz/annas-archive-cli</code>. Every search queries both libraries and lets you download straight to your shelf.",
    'catalog.tab.allSources': 'ALL SOURCES',
    'catalog.tab.zlib': 'Z-LIBRARY',
    'catalog.tab.anna': "ANNA'S ARCHIVE",
    'catalog.tab.popular': 'MOST POPULAR',
    'catalog.tab.recommended': 'RECOMMENDED',
    'catalog.tab.favorites': 'FAVORITES',
    'catalog.tab.history': 'HISTORY',
    'catalog.langLabel': 'PREFERRED LANGUAGES:',
    'catalog.langAll': 'ALL',
    'catalog.langCustomPh': '+ custom (e.g. dutch)',
    'catalog.filter.format': 'FORMAT',
    'catalog.filter.anyFormat': 'Any format',
    'catalog.filter.sortBy': 'SORT BY',
    'catalog.filter.default': 'Default',
    'catalog.filter.popular': 'Popular',
    'catalog.filter.bestMatch': 'Best Match',
    'catalog.filter.newest': 'Newest',
    'catalog.filter.year': 'Year',
    'catalog.filter.sizeLargest': 'Size (Largest)',
    'catalog.filter.sizeSmallest': 'Size (Smallest)',
    'catalog.filter.yearFrom': 'YEAR FROM',
    'catalog.filter.yearTo': 'YEAR TO',
    'catalog.filter.exact': 'EXACT MATCH',
    'catalog.auth.title': 'Z-Library session not active.',
    'catalog.auth.body': 'Run <code>zlib doctor</code> to find a working mirror and sign in to search &amp; download.',
    'catalog.auth.doctor': 'RUN DOCTOR',
    'catalog.auth.signIn': 'SIGN IN',
    'catalog.searching': "Searching Z-Library & Anna's Archive...",
    'catalog.loading': 'Loading {category}...',
    'catalog.empty': 'No books found for this query/filter.',
    'catalog.error': 'Error:',
    'catalog.errorGeneric': 'Failed to query libraries',
    'catalog.needQuery': 'Enter a title, author, or ISBN to search',
    'catalog.source.zlib': 'Z-LIBRARY',
    'catalog.source.anna': "ANNA'S ARCHIVE",
    'catalog.download.zlib': 'DOWNLOAD (Z-LIB)',
    'catalog.download.anna': 'DOWNLOAD (ANNA)',
    'catalog.kindle': 'KINDLE',
    'catalog.kindleTitle': 'Download & Send to Kindle',
    'catalog.missingData': 'Missing book data',
    'catalog.missingMd5': "Missing Anna's Archive MD5/URL",
    'catalog.annaQueued': 'Downloading "{title}" from Anna\'s Archive — it will be ready in a while...',
    'catalog.annaError': "Anna's Archive error: {error}",
    'catalog.missingId': 'Missing Z-Library book ID',
    'catalog.saving': 'SAVING FROM Z-LIB...',
    'catalog.zlibFailed': 'Z-Library download failed: {error}',
    'catalog.zlibSaved': 'Saved "{title}" from Z-Library to your Library!',

    'terminal.title': 'TERMINAL',
    'terminal.blurb': 'Full <code>heartleo/zlib</code> CLI access inside Fazelib. Run <code>doctor</code>, <code>profile</code>, <code>config</code>, <code>meta</code>, <code>kindle</code>, or install/update <code>zlib</code> with one click.',
    'terminal.installZlib': 'install zlib CLI',
    'terminal.cmdPh': 'Type any zlib command, e.g. search "dune" --ext epub',
    'terminal.ready': 'Ready. Click a preset above or type any `zlib` command.',
    'terminal.running': 'Running...',
    'terminal.exitCode': '(exit code {code})',

    'reader.back': '← LIBRARY',
    'reader.toc': 'TOC',
    'reader.noBook': 'No book open',
    'reader.fontDec': 'Decrease Font',
    'reader.fontInc': 'Increase Font',
    'reader.theme': 'Reader Theme',
    'reader.theme.cozyDark': 'Cozy Dark',
    'reader.theme.warmPaper': 'Warm Paper',
    'reader.theme.crispLight': 'Crisp Light',
    'reader.flowPaginated': 'PAGINATED',
    'reader.flowScrolled': 'SCROLLED',
    'reader.tocHeader': 'TABLE OF CONTENTS',
    'reader.empty.title': 'NO BOOK OPEN',
    'reader.empty.body': 'Select a book from your <strong>Library</strong> or download one from the <strong>Catalog</strong> to start reading.',
    'reader.empty.cta': 'GO TO LIBRARY',
    'reader.prev': '‹ PREV',
    'reader.next': 'NEXT ›',
    'reader.section': 'Section',
    'reader.openFailed': 'Could not open book: {error}',

    'setup.title': 'SETUP',
    'setup.blurb': 'Install Fazelib to your system, create a Desktop shortcut, manage <code>heartleo/zlib</code>, and review open-source attributions.',
    'setup.installer.title': 'PORTABLE INSTALLER & SHORTCUT',
    'setup.installer.desc': "Installs Fazelib locally, ensures <code>heartleo/zlib</code> and <code>anna</code> CLIs are installed, and creates a desktop/application launcher shortcut.",
    'setup.installer.checking': 'Checking installation status...',
    'setup.installer.run': 'INSTALL & CREATE SHORTCUT',
    'setup.installer.checkClis': 'INSTALL / CHECK CLIS',
    'setup.cli.title': 'CLI INSTALLATION ORDERS',
    'setup.cli.desc': 'Fazelib wraps the official <code>heartleo/zlib</code> and <code>meurz/annas-archive-cli</code> CLIs. You can install or update them anytime via your terminal:',
    'setup.cli.signIn': 'SIGN IN TO Z-LIBRARY',
    'setup.credits.title': 'OPEN-SOURCE ATTRIBUTIONS & LICENSES',
    'setup.credits.intro': 'Fazelib v1.0 stands on the shoulders of these open-source projects:',
    'setup.status.os': 'OS: {value}',
    'setup.status.exe': 'App Executable: {value}',
    'setup.status.installed': 'Installed Copy: {value} ({dir})',
    'setup.status.shortcut': 'Desktop Launcher: {value} ({path})',
    'setup.status.yes': 'Yes',
    'setup.status.no': 'No',
    'setup.status.created': 'Created',
    'setup.status.notYet': 'Not yet',
    'setup.status.zlib': 'zlib CLI: {value}',
    'setup.status.anna': 'anna CLI: {value}',
    'setup.status.notInstalled': 'Not installed',
    'setup.running': 'Running installation steps...',
    'setup.done': 'Installation & shortcut complete!',
    'setup.doneWarn': 'Completed with warnings (see log)',
    'setup.desc.win': 'Installs <code>Fazelib.exe</code> to <code>%LOCALAPPDATA%\\Fazelib</code>, ensures <code>heartleo.zlib</code> is installed via <code>winget</code>, and creates a Desktop &amp; Start Menu shortcut.',
    'setup.desc.linux': 'Installs <code>fazelib</code> to <code>~/.local/bin</code>, installs <code>heartleo/zlib</code> &amp; <code>anna</code> CLIs to <code>~/.local/bin</code>, and creates an XDG application launcher (<code>~/.local/share/applications/fazelib.desktop</code>).',
    'setup.desc.macos': 'Links <code>Fazelib.app</code> to your Desktop and ensures <code>heartleo/zlib</code> (via Homebrew) and <code>anna</code> CLIs are installed.',
    'setup.cliDesc.win': 'Fazelib wraps the official <code>heartleo/zlib</code> CLI. You can install or update it anytime via PowerShell or the Terminal tab:',
    'setup.cliDesc.linux': 'Fazelib wraps the official <code>heartleo/zlib</code> and <code>meurz/annas-archive-cli</code> CLIs. You can install or update them anytime in a Linux shell:',
    'setup.cliDesc.macos': 'Fazelib wraps the official <code>heartleo/zlib</code> and <code>meurz/annas-archive-cli</code> CLIs. You can install or update them anytime via Terminal:',
    'setup.preset.win': 'winget install heartleo.zlib',
    'setup.preset.linux': 'install zlib CLI (Linux)',
    'setup.preset.macos': 'brew install zlib-cli',

    'lang.title': 'INTERFACE LANGUAGE',
    'lang.desc': "Choose Fazelib's interface language. Changes apply instantly and are remembered on next launch.",
    'lang.en': 'English',
    'lang.zhCN': '简体中文',
    'lang.auto': 'Follow system',
    'lang.current': 'Current language: {name}',

    'login.title': 'Z-LIBRARY SIGN IN',
    'login.step1': '1. Find a working domain in your region:',
    'login.doctor': 'RUN ZLIB DOCTOR',
    'login.domain': 'DOMAIN',
    'login.email': 'EMAIL',
    'login.password': 'PASSWORD',
    'login.cookies': 'OR NETSCAPE COOKIES FILE (OPTIONAL)',
    'login.logout': 'LOGOUT',
    'login.signIn': 'SIGN IN',
    'login.signingIn': 'Signing in...',
    'login.signedIn': 'Signed in!',
    'login.failed': 'Login failed',
    'login.loggedOut': 'Logged out',
    'login.ok': 'Signed in to Z-Library',
    'login.checkingMirrors': 'Checking working Z-Library mirrors...',
    'login.noDomains': 'No working domains found',
    'login.selected': 'Selected {url}',
  },
  'zh-CN': {},
};

let current = 'en';
const listeners = new Set();

function detectInitialLocale() {
  const saved = localStorage.getItem('fazelib_locale');
  if (saved && SUPPORTED_LOCALES.includes(saved)) return saved;
  const langs = navigator.languages && navigator.languages.length
    ? navigator.languages
    : [navigator.language || 'en'];
  for (const l of langs) {
    if (/^zh\b/i.test(l)) return 'zh-CN';
  }
  return 'en';
}

function interpolate(str, vars) {
  if (!vars) return str;
  return String(str).replace(/\{(\w+)\}/g, (m, k) =>
    Object.prototype.hasOwnProperty.call(vars, k) ? String(vars[k]) : m
  );
}

/** Translate a key. Falls back to English, then to the key itself. */
export function t(key, vars) {
  const table = LOCALES[current] || {};
  const fallback = LOCALES.en || {};
  const raw = table[key] !== undefined ? table[key] : fallback[key] !== undefined ? fallback[key] : key;
  return interpolate(raw, vars);
}

export function getLocale() {
  return current;
}

export function localeTag() {
  return current === 'zh-CN' ? 'zh-CN' : 'en';
}

export function onLocaleChange(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

function readVars(el) {
  const raw = el.dataset.i18nVars;
  if (!raw) return undefined;
  try {
    return JSON.parse(raw);
  } catch {
    return undefined;
  }
}

/** Re-apply every translation attribute inside `root`. */
export function applyTranslations(root = document) {
  root.querySelectorAll('[data-i18n]').forEach((el) => {
    el.textContent = t(el.dataset.i18n, readVars(el));
  });
  root.querySelectorAll('[data-i18n-html]').forEach((el) => {
    el.innerHTML = t(el.dataset.i18nHtml, readVars(el));
  });
  root.querySelectorAll('[data-i18n-ph]').forEach((el) => {
    el.setAttribute('placeholder', t(el.dataset.i18nPh, readVars(el)));
  });
  root.querySelectorAll('[data-i18n-title]').forEach((el) => {
    el.setAttribute('title', t(el.dataset.i18nTitle, readVars(el)));
  });
  root.querySelectorAll('[data-i18n-aria]').forEach((el) => {
    el.setAttribute('aria-label', t(el.dataset.i18nAria, readVars(el)));
  });
}

/** Switch the active locale, persist it, and refresh the document. */
export function setLocale(locale, { persist = true } = {}) {
  if (!SUPPORTED_LOCALES.includes(locale)) locale = 'en';
  current = locale;
  document.documentElement.lang = localeTag();
  if (persist) {
    localStorage.setItem('fazelib_locale', locale);
    // Mirror to the backend so Rust-side messages use the same language.
    fetch('/api/state/language', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ language: locale }),
    }).catch(() => {});
  }
  applyTranslations(document);
  document.querySelectorAll('[data-locale-option]').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.localeOption === locale);
  });
  listeners.forEach((fn) => {
    try {
      fn(locale);
    } catch (e) {
      console.error('locale listener failed', e);
    }
  });
}

/**
 * Register a locale dictionary. Kept as a function so additional languages can
 * be added later without touching the rest of the app.
 */
export function registerLocale(locale, dictionary) {
  LOCALES[locale] = { ...(LOCALES[locale] || {}), ...dictionary };
}

export function initI18n(locale) {
  current = SUPPORTED_LOCALES.includes(locale) ? locale : detectInitialLocale();
  document.documentElement.lang = localeTag();
  applyTranslations(document);
  return current;
}