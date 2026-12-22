import { tr } from '../lib/i18n'

export function Missing() {
  return (
    <header className="opening">
      <h1 tabIndex={-1}>{tr('There is nothing at this address', 'Hier gibt es nichts', 'Qui non c’è nulla')}</h1>
      <p className="lead">{tr(
        <>The link may be old, or a player may have changed clubs. <a href="#/season">Go to the season</a> or <a href="#/players">find a player</a>.</>,
        <>Der Link ist vielleicht alt, oder ein Spieler hat den Klub gewechselt. <a href="#/season">Zur Saison</a> oder <a href="#/players">Spieler suchen</a>.</>,
        <>Il link potrebbe essere vecchio, oppure un giocatore ha cambiato club. <a href="#/season">Vai alla stagione</a> o <a href="#/players">cerca un giocatore</a>.</>,
      )}</p>
    </header>
  )
}
