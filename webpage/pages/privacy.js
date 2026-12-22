import Head from "next/head";

// Mirrors docs/privacy.md (the Microsoft Store listing links here).
export default function Privacy() {
  return (
    <main className="page">
      <Head>
        <title>Privacy policy · Ad Atomos</title>
        <meta name="viewport" content="width=device-width, initial-scale=1" />
      </Head>
      <h1>Privacy policy</h1>
      <p className="small">Ad Atomos (desktop app and web page). Last updated 22 December 2026.</p>
      <p>
        <b>Ad Atomos collects no personal information.</b> It has no accounts, no analytics, no advertising, no tracking
        and no cookies, and the app never connects to the internet.
      </p>
      <ul>
        <li>
          <b>Desktop app.</b> Your environments and settings are saved only on your computer, in{" "}
          <code>%LOCALAPPDATA%\Ad Atomos</code> on Windows (<code>~/Library/Application Support/Ad Atomos</code> on
          macOS, <code>~/.local/share/Ad Atomos</code> on Linux). Nothing is sent anywhere. The installer and install
          scripts leave these files when you uninstall, so you don&apos;t lose your work; delete the folder to remove
          them. If you installed from the Microsoft Store, Windows keeps them with the app and removes them when you
          uninstall it.
        </li>
        <li>
          <b>Web page.</b> The simulation runs entirely in your browser. Your current environment is kept in your
          browser&apos;s local storage and never leaves your device. The site is hosted by Vercel, which, like any web
          host, processes basic request information (such as your IP address and browser type) to deliver the pages
          and keep them secure; see Vercel&apos;s privacy policy. Ad Atomos itself adds nothing to that.
        </li>
        <li>
          <b>Files you save or open</b> stay wherever you put them.
        </li>
      </ul>
      <p>
        Questions: <a href="mailto:pymite6941@gmail.com">pymite6941@gmail.com</a>
      </p>
      <p>
        <a href="/">← Back to Ad Atomos</a>
      </p>
    </main>
  );
}
