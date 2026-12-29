// Choosing and removing a product's logo: the file read and drawn before it is sent, the save in
// flight, and why one failed.

import { useState } from "react";
import { describe } from "../shared/errors";
import { useFailure } from "../shared/lateFailures";

/** The server's own limit. */
const MAX_BYTES = 64 * 1024;

/** Whether a browser can draw `svg`, tried as the pages show it: in an `<img>`. */
function draws(svg: string): Promise<boolean> {
  return new Promise((resolve) => {
    const image = new Image();
    image.onload = () => resolve(true);
    image.onerror = () => resolve(false);
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  });
}

export function useProductLogo(save: (svg: string | null) => Promise<void>) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fail = useFailure((failure) => setError(failure instanceof Unusable ? failure.message : describe(failure)));

  async function send(svg: () => Promise<string | null>) {
    setBusy(true);
    setError(null);
    try {
      await save(await svg());
    } catch (failure) {
      fail(failure);
    } finally {
      setBusy(false);
    }
  }

  async function read(file: File): Promise<string> {
    if (file.size > MAX_BYTES) throw new Unusable("This file is over 64 KB. Choose a smaller SVG.");
    const svg = await file.text();
    if (!(await draws(svg))) throw new Unusable("This file isn't an SVG that a browser can show. Choose another one.");
    return svg;
  }

  return { busy, error, choose: (file: File) => send(() => read(file)), remove: () => send(() => Promise.resolve(null)) };
}

/** A file that can't be a logo, with the reason in plain words. */
class Unusable extends Error {}
