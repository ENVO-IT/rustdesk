---
trigger: always_on
---

# ENVO IT Command Center Design System v1.7

Gælder for nye og ændrede sider. Projektets domæneregler har forrang. I ELP er `.agents/rules/71-report-ease-rules.md` autoriteten for rapporter og `.agents/rules/10-mobile-rules.md` for `/m/`. Bevar disse henvisninger ved synkronisering og opret ikke parallelle kopier af rapportreglerne.

---

## 1) Grundprincip
- **Alle UI-elementer** SKAL bruge standard Tailwind utility-klasser og Shadcn-komponenter.
- **Ingen custom CSS-klasser** i globals.css til layout, kort, tabeller, stat cards, pagination eller loading states.
- Tilladt i globals.css: semantiske tokens i lys/mørk (`workspace`, `card`, `border-strong`, `border`, `primary` osv.), globale animationer (@keyframes), font-faces, login-side CSS og nødvendige tredjeparts-overrides.

---

## 2) Logo (KRITISK)
- **Logo-fil**: `public/logo.svg` — kopieres fra Command Center repo (`assets/logo.svg`)
- **Logo-farve**: `rgb(159, 203, 174)` — MÅ ALDRIG ændres i SVG'en
- **Desktop header**: `<Logo size="sm" />` (100×25px) — bruges som det er, ingen filter
- **Login-side**: `<Logo size="lg" />` (200×50px) — bruges som det er, ingen filter
- **Mobil dark header**: `<Image src="/logo.svg" ... style={{ filter: 'brightness(1.3)' }} />` (80×20px)
- **ALDRIG skriv "ENVO IT" som tekst** — brug ALTID logo SVG'en via `<Logo>` komponenten
- **ALDRIG lav en hvid/mørk version** — brug CSS `filter: brightness()` til mørke baggrunde

---

## 3) Obligatorisk layout
- **Header**: Bevar projektets etablerede sticky shell; semantisk `bg-card`, ENVO IT logo (sm) via `<Logo>`, produktnavn efter divider
- **Profilbillede**: ALTID fra /api/me/photo (Microsoft Entra ID Graph API), fallback til initialer
- **Sidebar**: Genbrug projektets etablerede navigation; `bg-card` og semantisk kant. ELP beholder sin særskilte mobil-shell frem for en ny hamburger-menu
- **Main**: flex-1 p-3 sm:p-6 lg:p-8, bg-workspace
- **Login**: Identisk login-side med grøn gradient, Microsoft-knap, ENVO IT logo (lg) via `<Logo>`

---

## 4) Stat Cards / KPI Kort
Brug Shadcn Card + CardContent:
- Grid og antal følger opgaven; fx `grid gap-4 sm:grid-cols-3`. Undgå automatisk seks kort på alle sider
- Klikbare kort bruger en rigtig knap med handlingslabel/pil; aktivt filter vises med `ring-2 ring-ring`
- Hover: `hover:bg-muted` på handlingen; passive kort/status har ingen pointer eller hover-skygge
- **Klik** åbner det tallet beskriver; et togglefilter kan nulstilles ved andet klik, hvis det er det etablerede mønster
- Nulstil currentPage til 1 ved ændret søgning/filter/sortering; begræns til gyldig side når data skrumper

---

## 5) Tabel-layout (komplet mønster)

### Arkitektur (top → bund):
1. **KPI Stat Cards** → klik filtrerer tabellen
2. **Filter Toolbar** → søgefelt + chip-filtre + nulstil-knap (separat `bg-card rounded-xl mb-6`)
3. **Resultat-info** → `text-sm text-muted-foreground font-medium pb-2`
4. **Tabel** → `bg-card border border-border-strong shadow-sm rounded-xl overflow-hidden`
5. **Pagination** → sliding window (max 5 sider), aktiv = `bg-primary text-primary-foreground`

### Tabel-specifikationer:
- Container: `bg-card border border-border-strong shadow-sm rounded-xl overflow-hidden`
- Header: `bg-muted/40 border-b border-border`
- Header celle: `text-xs font-semibold text-muted-foreground uppercase tracking-wider`
- **Sortérbar header**: brug en rigtig `button` med synligt fokus, `<ArrowUpDown>` og `aria-sort` på den relevante `<th>`
- Body: `divide-y divide-border`
- Row hover: `hover:bg-muted/40 transition-colors cursor-pointer`
- **Row click**: kan være en genvej; primær celle har et rigtigt `Link`, der også kan åbnes i ny fane
- **Row actions**: `<MoreVertical>` i navngivet `Button outline h-11 w-11` med `onClick={e => e.stopPropagation()}`
- **Klikbare tal-links**: `text-primary underline underline-offset-4`; kendt nul er læsbart og adskilles fra ukendt
- Responsiv: kompakte rækker/kort bevarer nødvendige data, søgning og sortering

### Filter Toolbar:
- Søgefelt: `pl-9 min-h-[44px] bg-muted/40 border-border-strong focus-visible:ring-ring`
- Aktiv chip: `bg-primary/10 text-primary ring-1 ring-primary/30`
- Inaktiv chip: `bg-muted/40 text-muted-foreground hover:bg-muted border border-border-strong`
- Nulstil: sekundær knap med `border-input text-primary` (kun synlig ved aktive filtre)

### Sortering (client-side):
- `toggleSort(column)`: klik på samme = flip asc/desc, klik ny = sæt asc
- Sort i `useMemo` med `localeCompare` (tekst) eller numerisk sammenligning

---

## 6) States
### Loading
```tsx
<div className="flex flex-col items-center justify-center py-20">
  <div className="h-8 w-8 border-2 border-border-strong border-t-primary rounded-full animate-spin" />
  <p className="text-sm text-muted-foreground mt-4">Henter data...</p>
</div>
```

### Empty
```tsx
<div className="flex flex-col items-center justify-center py-12 text-muted-foreground">
  <Icon className="w-12 h-12 mb-3 opacity-20" />
  <span className="text-sm font-medium text-center">Ingen resultater</span>
</div>
```

### Error
```tsx
<div className="flex flex-col items-center justify-center py-20 text-center">
  <AlertCircle className="h-10 w-10 text-slate-300 mb-3" />
  <p className="font-medium text-foreground">Fejlbesked</p>
  <button type="button" className="mt-3 min-h-11 border border-input focus-visible:ring-2 focus-visible:ring-ring px-4 py-2 text-sm font-medium text-primary bg-muted hover:bg-accent rounded-lg transition-colors">
    Prøv igen
  </button>
</div>
```

---

## 7) Farvepalette
| Anvendelse | Klasse |
|-----------|--------|
| Primær handling | `bg-primary text-primary-foreground` / `text-primary` |
| Baggrund | `bg-card` (cards), `bg-workspace` (page) |
| Ydre / indre kant | `border-border-strong` / `border-border` |
| Tekst primær | `text-foreground` |
| Tekst sekundær | `text-muted-foreground` |
| Hjælp og metadata | `text-muted-foreground` i læsbar kontrast |
| Hover | `hover:bg-muted/40` |
| Shadow | `shadow-sm` på arbejdssektion; passivt indhold har ikke hover-skygge |
| Afrunding | `rounded-xl` |
| FORBUDT | Violet/indigo/purple som accent |

---

## 8) Typografi
- Font: Inter (300, 400, 500, 600, 700)
- Page heading: `text-2xl sm:text-[1.75rem] font-semibold tracking-tight`
- Page subtitle: `mt-1 text-sm text-muted-foreground`
- Sektionstitel: `text-lg font-semibold`; labels: `text-sm font-medium`; nødvendige labels er ikke 10 px lys uppercase

---

## 9) Forbudte mønstre
| ❌ Gør IKKE | ✅ Gør i stedet |
|-------------|----------------|
| Custom CSS-klasser for layout | Tailwind utilities |
| Glassmorphism på cards | `bg-card border border-border-strong shadow-sm rounded-xl` |
| Custom stat-card klasser | Shadcn Card + CardContent |
| Custom tabel-klasser | Tailwind direkte på HTML elementer |
| `hidden-mobile` klasser | Responsive utilities og kortvisning med bevaret information |

---

## 10) Firmanavn
- ENVO IT A/S — aldrig "ApS"
- Support: support@envo-it.dk
- Design version: Command Center v1.7

---

## 11) Ved nye sider
1. Kopiér `logo.svg` til `public/` og opret `<Logo>` komponent (se §2)
2. Importér Card, CardContent fra @/components/ui/card til KPI-kort (§4)
3. Brug fælles tabel-/listemønster, når det er relevant; projektets rapportregler har forrang
4. Brug loading/error/empty mønstrene (§6)
5. Opret ALDRIG nye CSS-klasser i globals.css for layout
6. Test begge temaer, desktop/smal, relevante mobilruter, tastatur og synligt fokus
7. Profilbillede ALTID via /api/me/photo endpoint
8. ALDRIG skriv "ENVO IT" som tekst — brug ALTID `<Logo>` komponenten

---

## 12) Rapportsider
- Projektets rapportregler er autoriteten. I ELP læses `.agents/rules/71-report-ease-rules.md`; henvis til den frem for at vedligeholde parallelle rapportregler.
- Andre projekter kan bruge `design-system/12-report-design.md` og `snippets/report-workspace.tsx` som reference. Genbrug eksisterende ReportWorkspace-familie frem for lokale kopier.

---

## 13) Arbejdsområder, formularer og interaktion (v1.7)
- Side: `bg-workspace`; sektion: `bg-card border-border-strong`; indre grupper: afstand og eventuelt `bg-muted/40`; delere: `border-border`.
- Lange sider viser én relevant opgave ad gangen. Status, næste skridt og blokeringer er synlige før detaljer.
- Faneskift bevarer kladder, filtre, sortering, side og åbenhed. Kundeskift nulstiller kundespecifik tilstand. Bevarede paneler må ikke automatisk starte alle netværkskald.
- Regler adskiller **Når — betingelser** og **Så — tildelinger**. Vis valgte adgange før søgning; “Tilføj person/postkasse” åbner picker efter behov. Adgangsretning forklares med ord.
- Bevar regelrækkefølge, første-match-adfærd, defaults, rettigheder og bekræftelser.
- Inputs har synlige labels og feltfejl. Gemmefejl bevarer kladden; gem-status står ved handlingen.
- Brug rigtige knapper, links, faner og fold-ud med chevron. Passive kort/statusmærker ligner ikke handlinger. Hover er ekstra feedback, ikke eneste signal om klikbarhed.
- Primære trykmål er mindst 44 px. Synligt fokus og læsbar kontrast gælder i begge temaer. Ikonknapper har navne; status bruger tekst sammen med farve.
- Åbning af picker fokuserer søgningen; Luk/Escape vender tilbage til udløseren. Mål sticky-offset og giv plads under fast Gem, så fokus og indhold ikke dækkes.
- Følg projektets dokumentations-, vejlednings-, i18n- og releasekrav. Se `11-advanced-patterns.md` §10 og `04-components.md`.
