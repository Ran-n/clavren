// Where Clavren lives: the addresses the About card links to, in one place. The third-party
// licences are this server's own file, made by the dashboard's build (build/thirdPartyLicences.ts).

const REPOSITORY = "https://github.com/Ran-n/clavren";

export const PROJECT = {
  name: "Clavren",
  description: "Licence server for desktop applications",
  author: "Ran#",
  company: { name: "Breren", url: "https://breren.com" },
  licence: { name: "PayBack License v2.1", url: `${REPOSITORY}/blob/main/LICENSE` },
  links: [
    { label: "Source", url: REPOSITORY },
    { label: "Releases", url: `${REPOSITORY}/releases` },
    { label: "Changelog", url: `${REPOSITORY}/blob/main/CHANGELOG.md` },
    { label: "Report a problem", url: `${REPOSITORY}/issues` },
    { label: "Third-party licences", url: "/third-party-licences.txt" },
  ],
} as const;
