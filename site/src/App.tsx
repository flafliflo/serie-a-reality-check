import { useEffect, useState } from 'react'
import { data, LATEST, matchById, playerById, teamById } from './lib/data'
import { day } from './lib/format'
import { LANGUAGES, setLang, tr, useLang, type Lang } from './lib/i18n'
import { useRoute, type Page } from './lib/router'
import { Forecast } from './pages/Forecast'
import { Matchup } from './pages/Matchup'
import { MatchPage } from './pages/MatchPage'
import { Method } from './pages/Method'
import { Missing } from './pages/Missing'
import { Players } from './pages/Players'
import { PlayerPage } from './pages/PlayerPage'
import { Season } from './pages/Season'
import { Team } from './pages/Team'
import { Transfers } from './pages/Transfers'
import { TipProvider } from './ui/parts'

const nav = (): [Page, string][] => [
  ['season', tr('Season', 'Saison', 'Stagione')], ['forecast', tr('Forecast', 'Prognose', 'Previsione')], ['players', tr('Players', 'Spieler', 'Giocatori')],
  ['transfers', tr('Transfers', 'Transfers', 'Mercato')], ['matchup', tr('Matchups', 'Duelle', 'Sfide')], ['method', tr('Method', 'Methode', 'Metodo')],
]

function LanguagePicker({ lang }: { lang: Lang }) {
  return (
    <select className="lang" aria-label={tr('Language', 'Sprache', 'Lingua')} value={lang} onChange={(e) => setLang(e.target.value as Lang)}>
      {LANGUAGES.map(([id, name]) => <option key={id} value={id} lang={id}>{name}</option>)}
    </select>
  )
}

function ThemeButton() {
  const [theme, setTheme] = useState(() => document.documentElement.dataset.theme ?? (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'))
  const other = theme === 'dark' ? 'light' : 'dark'
  const label = other === 'dark' ? tr('Switch to dark mode', 'Dunkles Design einschalten', 'Passa al tema scuro') : tr('Switch to light mode', 'Helles Design einschalten', 'Passa al tema chiaro')
  return (
    <button type="button" className="theme" aria-label={label} title={label} onClick={() => {
      document.documentElement.dataset.theme = other
      try { localStorage.setItem('theme', other) } catch { /* not remembered */ }
      setTheme(other)
    }}>
      <svg viewBox="0 0 20 20" width="20" height="20" aria-hidden="true"><circle cx="10" cy="10" r="7" fill="none" stroke="currentColor" strokeWidth="2" /><path d="M10 3a7 7 0 0 1 0 14z" fill="currentColor" /></svg>
    </button>
  )
}

export function App() {
  const { page, args } = useRoute()
  const lang = useLang()
  useEffect(() => {
    const name = nav().find(([id]) => id === page)?.[1]
    document.title = page === 'season' ? 'Serie A reality check' : `${name ?? teamById[args[0]]?.name ?? playerById[args[0]]?.name ?? (matchById[args[0]] && args[0]) ?? tr('Not found', 'Nicht gefunden', 'Pagina non trovata')} | Serie A reality check`
  }, [page, args, lang])
  const season = data.season.replace('-', '/')
  const updated = day(data.updated)
  return (
    <TipProvider>
      <a className="skip" href="#main" onClick={(e) => { e.preventDefault(); document.querySelector<HTMLElement>('h1')?.focus() }}>{tr('Skip to content', 'Zum Inhalt', 'Vai al contenuto')}</a>
      <header className="site">
        <a className="brand" href="#/season">Serie A reality check</a>
        <nav aria-label={tr('Main', 'Hauptmenü', 'Menu principale')}>
          {nav().map(([id, text]) => <a key={id} href={`#/${id}`} aria-current={page === id ? 'page' : undefined}>{text}</a>)}
        </nav>
        <LanguagePicker lang={lang} />
        <ThemeButton />
      </header>
      <main id="main">
        {page === 'season' && <Season />}
        {page === 'forecast' && <Forecast />}
        {page === 'players' && <Players />}
        {page === 'matchup' && <Matchup args={args} />}
        {page === 'method' && <Method />}
        {page === 'team' && <Team key={args[0]} id={args[0]} />}
        {page === 'player' && <PlayerPage key={args[0]} id={args[0]} />}
        {page === 'match' && <MatchPage key={args[0]} id={args[0]} />}
        {page === 'transfers' && <Transfers />}
        {page === 'missing' && <Missing />}
      </main>
      <footer>
        <p>{tr(`Season ${season}, after matchday ${LATEST}. Data last changed on ${updated}.`, `Saison ${season}, nach dem ${LATEST}. Spieltag. Daten zuletzt geändert am ${updated}.`, `Stagione ${season}, dopo la ${LATEST}ª giornata. Ultima modifica dei dati: ${updated}.`)}</p>
        <p>{tr(
          <>Predictions are estimates, not betting advice. Data from <a href="#/method">Wikipedia (CC BY-SA 4.0) and openfootball</a>. An independent fan project, not connected to Lega Serie A or any club. Club logos are trademarks of their owners.</>,
          <>Die Prognosen sind Schätzungen und keine Wetttipps. Daten von <a href="#/method">Wikipedia (CC BY-SA 4.0) und openfootball</a>. Ein unabhängiges Fanprojekt ohne Verbindung zur Lega Serie A oder zu einem Klub. Die Vereinslogos sind Marken ihrer Inhaber.</>,
          <>Le previsioni sono stime, non consigli per scommettere. Dati da <a href="#/method">Wikipedia (CC BY-SA 4.0) e openfootball</a>. Progetto indipendente di un tifoso, non legato alla Lega Serie A né ad alcun club. I loghi sono marchi dei rispettivi club.</>,
        )}</p>
      </footer>
    </TipProvider>
  )
}
