/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:11.423799
+ Revised: 	2026/12/28 15:17:11.423799
*/

// A QR code the server drew, as an image's source: an image runs nothing the SVG might hold.

export function qrSource(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}
