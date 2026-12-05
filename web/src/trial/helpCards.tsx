// Every "?" card of the app laid out on one page, as the page shows them, to
// look the pictures over: /help-pictures.html on the dev server.

import { createRoot } from "react-dom/client";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "../app.css";
import { HELP, type HelpEntry } from "../components/help";

function Card({ topic, entry }: { topic: string; entry: HelpEntry }) {
  return (
    <figure style={{ margin: 0 }}>
      <span className={`help-card${entry.picture ? " with-picture" : ""}`} style={{ position: "static" }}>
        {entry.picture}
        <span>
          <strong>{entry.title}</strong>
          {entry.text}
        </span>
      </span>
      <figcaption style={{ fontSize: 11, color: "var(--muted)", marginTop: 4 }}>{topic}</figcaption>
    </figure>
  );
}

const entries = Object.entries(HELP) as [string, HelpEntry][];
const only = new URLSearchParams(location.search).get("only")?.split(",");
// ?zoom=3 shows them three times the size, to look at the lines closely.
const zoom = Number(new URLSearchParams(location.search).get("zoom")) || 1;
const shown = entries.filter(([topic, entry]) => (only ? only.includes(topic) : entry.picture));

createRoot(document.getElementById("root")!).render(
  <main style={{ display: "flex", flexWrap: "wrap", gap: 20, padding: 20, alignItems: "flex-start", zoom }}>
    {shown.map(([topic, entry]) => (
      <Card key={topic} topic={topic} entry={entry} />
    ))}
  </main>,
);
