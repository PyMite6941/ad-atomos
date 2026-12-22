import { Head, Html, Main, NextScript } from "next/document";

export default function Document() {
  return (
    <Html lang="en">
      <Head>
        <meta
          name="description"
          content="Ad Atomos: microbes, DNA, atoms, reactions, neurons, enzymes and nerve fibres you can set up and watch, in your browser."
        />
        <link rel="icon" type="image/png" href="/icon.png" />
      </Head>
      <body>
        <Main />
        <NextScript />
      </body>
    </Html>
  );
}
