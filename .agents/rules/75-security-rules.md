---
trigger: always_on
---

# ENVO IT Sikkerhedsbaseline v1.6

Gælder for AL ny og ændret kode i dette projekt. Server-side er sandheden; klient-gating er kun høflighed.

Skrevet til standard-stacken (Next.js, NextAuth + Entra ID, Prisma, zod). Anden stack: oversæt mønstrene til stackens ækvivalenter — principperne er ufravigelige.

---

## 1) Autentificering og sessioner
- Al login via Microsoft Entra ID (NextAuth, JWT-strategi) — ALDRIG egne passwords.
- Bruger-opslag på Azure OID — aldrig email alene. Intern/ekstern udledes af tokenets tenant-id, aldrig af klient-input.
- Ingen fri tilmelding: pre-approval + afvisning af ukendte brugere med fejlkode.
- Session maxAge: 24 timer. Periodisk revalidering mod databasen (bruger findes, tenant aktiv).

## 2) Middleware (yderste lag — aldrig eneste lag)
- Eksplicit publicPaths-allowliste; hver offentlig sti SKAL have en kommentar om HVORFOR + alternativ tillidsmekanisme.
- Uautentificerede /api/*-kald → 401 JSON. ALDRIG redirect på API-ruter.
- Admin-segmenter (/admin, /api/admin) dobbelt-gates i middleware OVEN I route-guards.

## 3) Autorisation i hver route (forsvarsdybde)
- Permission-nøgler i formatet `ressource:handling`. ALDRIG `if (user.role === '...')`.
- API-handler: `getAuthorizedSession('x:y')` som FØRSTE linje. Server component: `requirePagePermission('x:y')`. UI: `hasEffectivePermission('x:y')` til at skjule knapper.
- Ukendt permission-nøgle → 403 (fail-closed), aldrig runtime-fejl eller stiltiende adgang.

## 4) Tenant-scoping (multi-tenant)
- tenantId kommer ALTID fra sessionen — aldrig fra body/query.
- Klient-leverede id'er: `findFirst({ where: { id, tenantId } })` — ALDRIG `findUnique({ where: { id } })` på tenant-ejede modeller.
- Fremmed/ukendt id → ensartet 404. Statusskift atomisk via `updateMany` med tilstandskrav i where.

## 5) Input og output
- Skrivende endpoints: auth → eksistens-tjek → zod-parse (delt schemas-modul) → forretningsregler → tenant-scopede reference-opslag → skriv → audit-log. I DEN rækkefølge.
- Klient-leverede fremmednøgler verificeres at eksistere OG tilhøre rette tenant før brug.
- DOMPurify på al LLM-/brugergenereret HTML (også print/PDF). Escaping-helper pr. eksternt query-sprog. Brugerdata i mails HTML-escapes.

## 6) Secrets
- ALDRIG secrets i kode, git, NEXT_PUBLIC_* eller klartekst-DB-felter. Følsomme felter krypteres AES-256-GCM via lib/encryption.ts og hedder `*Encrypted` (Bytes).
- Sammenligning af nøgler/tokens/signaturer: ALTID `secureCompare` (timingSafeEqual) — ALDRIG `===`.
- Tokens: CSPRNG (aldrig Math.random), kun hash i DB, vises én gang, sendes i header (ikke query), per-klient revokation.
- Ny secret = NY miljøvariabel med genereringskommando i .env.example — aldrig genbrug.

## 7) Offentlige endpoints
- Rate limit FØR database-opslag. Kill-switch via env-variabel.
- Alle afvisningsgrunde → samme 404. Infrastrukturfejl → 503 + Retry-After (må ALDRIG ligne afvisning).
- CORS-origins: EKSAKT match eller anchored regex — ALDRIG startsWith.
- Callbacks/webhooks: signatur-verifikation UBETINGET og FØR alle grene (også fejl-grenen); fail-closed hvis server-secret mangler; replay-beskyttelse med timestamp.

## 8) Audit og logs
- Alle væsentlige handlinger → central append-only audit-log via den delte helper (redaction af password/token/secret/key, fail-silent, kilde-attribution).
- Config-ændringer logger ALTID oldValue. Visning af følsomme værdier logges som handling.
- PII maskeres i driftslogs (maskEmail/maskId). ALDRIG tokens eller nøgler i logtekst — heller ikke præfikser.

## 9) Dokumentation af sikkerhedsændringer
- Commit-besked: teknisk (angrebsscenarie, løsning, positiv + negativ verifikation).
- Kundevendt changelog: KUN "**Sikkerhedsforbedring** – <kategori>." — beskriv ALDRIG sårbarheden.
- Sikkerhedskritiske linjer får en kommentar med truslen ("SIKKERHED: ... fordi ...").

## 10) Ved nye features
1. Eksterne input, cross-tenant-logik eller genereret indhold? → adversarielt review FØR deploy.
2. Ny offentlig rute? → kommentar i publicPaths + egen tillidsmekanisme + rate limit.
3. Ny secret? → .env.example + rotationsplan.
4. Nyt datafelt med persondata? → retention-tabel + evt. PII-maskering.
5. Brug de delte helpers (secure-compare, encryption, audit, rate-limit, pii) — opret ALDRIG en lokal variant.
