// A product's logo beside its name, or the name's first letter for a product without one (or whose
// logo doesn't load). Only ever an `<img>`: an SVG can carry scripts, which an `<img>` never runs.
// The name is always written next to it, so the picture itself says nothing to a screen reader.

import { useState } from "react";

export function ProductLogo({ name, url }: { name: string; url: string | null }) {
  const [failed, setFailed] = useState(false);
  if (url && !failed) return <img className="product-logo" src={url} alt="" onError={() => setFailed(true)} />;
  return (
    <span className="product-logo product-logo--letter" aria-hidden="true">
      {[...name.trim()][0]?.toUpperCase()}
    </span>
  );
}
