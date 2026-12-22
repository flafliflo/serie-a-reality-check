import { useMemo, useRef } from 'react'
import { forecast, goalPlayers, nextFixture, playerById, players, teamById, teams, type Player, type Venue } from '../lib/data'
import { num, percent, plural, signed } from '../lib/format'
import { article, tr } from '../lib/i18n'
import { useFlip } from '../lib/motion'
import { isKeeper, matchup } from '../lib/model'
import { matchupHref } from '../lib/router'
import { Choice, Crest, Rolling, useTip } from '../ui/parts'
import { PlayerPicker } from '../ui/PlayerPicker'
import { Missing } from './Missing'

const pairs = forecast.matchups
const go = (...a: Parameters<typeof matchupHref>) => { location.hash = matchupHref(...a) }
const fallback = goalPlayers.filter((p) => !p.left).sort((a, b) => b.goals! - a.goals!)[0]

function Result({ player, opponent, venue }: { player: Player; opponent: string; venue: Venue }) {
  const m = matchup(pairs, player, opponent, venue)
  const them = teamById[opponent].name
  const us = teamById[player.team].name
  const lo = article(player.team, us)
  const loro = article(opponent, them)
  const where = venue === 'home' ? tr(`at home to ${them}`, `zu Hause gegen ${them}`, `in casa contro ${loro}`) : tr(`away at ${them}`, `auswärts gegen ${them}`, `in trasferta contro ${loro}`)
  if (m.kind === 'none')
    return (
      <div className="result">
        <h2>{player.name} {where}</h2>
        <p>{tr(`There are no clear statistics for ${player.name} this season, so we don’t predict this one. ${us} have a ${percent(m.view.win)} chance of winning the game.`, `Für ${player.name} gibt es diese Saison keine klaren Statistiken, deshalb geben wir keine Prognose ab. ${us} gewinnt das Spiel mit ${percent(m.view.win)} Wahrscheinlichkeit.`, `Per ${player.name} non ci sono statistiche chiare in questa stagione, quindi non facciamo previsioni. ${article(player.team, us, true)} ha il ${percent(m.view.win)} di probabilità di vincere.`)}</p>
      </div>
    )
  const p = player.projection
  const scored = player.against[opponent] ?? 0
  return (
    <div className="result" aria-live="polite">
      <h2>{player.name} {where}</h2>
      <p className="big"><strong><Rolling value={m.chance} /></strong><span>{m.kind === 'keeper' ? tr(`chance that ${us} keep a clean sheet`, `Chance, dass ${us} ohne Gegentor bleibt`, `probabilità che ${lo} non subisca gol`) : tr('chance of scoring, if they play', 'Chance auf ein Tor, falls er spielt', 'probabilità di segnare, se gioca')}</span></p>
      {m.kind === 'goals' && (
        <>
          <p className="soft">{tr(`Between ${percent(m.low)} and ${percent(m.high)} is realistic, given how much we know about this player.`, `Realistisch sind ${percent(m.low)} bis ${percent(m.high)}, je nachdem, wie viel wir über den Spieler wissen.`, `È realistico un valore tra ${percent(m.low)} e ${percent(m.high)}, in base a quanto sappiamo del giocatore.`)}</p>
          <div className="chances">
            {[tr('No goal', 'Kein Tor', 'Nessun gol'), tr('1 goal', '1 Tor', '1 gol'), tr('2 goals', '2 Tore', '2 gol'), tr('3 or more', '3 oder mehr', '3 o più')].map((text, i) => (
              <div key={text}><span className="column"><b>{percent(m.chances[i])}</b><i style={{ height: `${m.chances[i] * 82}%` }} /></span><span>{text}</span></div>
            ))}
          </div>
        </>
      )}
      <h3>{tr('What drives it', 'Was dahintersteckt', 'Da cosa dipende')}</h3>
      <ul className="drivers">
        {m.kind === 'goals' ? (
          <>
            <li><b>{num(p.currentRate!, 2)}</b><span>{tr(
              `goals per appearance, our estimate from ${plural(player.apps ?? 0, 'game')} this season${player.lastSeason ? ` and ${player.lastSeason.apps} last season` : ''}`,
              `Tore pro Einsatz, geschätzt aus ${plural(player.apps ?? 0, 'Spiel', 'Spielen')} in dieser Saison${player.lastSeason ? ` und ${player.lastSeason.apps} in der letzten` : ''}`,
              `gol a presenza, stimati da ${plural(player.apps ?? 0, 'partita', 'partite')} in questa stagione${player.lastSeason ? ` e ${player.lastSeason.apps} nella scorsa` : ''}`,
            )}</span></li>
            <li><b>{signed((m.factor - 1) * 100)}%</b><span>{tr(`goals for ${us} in this game compared with their average one`, `Tore für ${us} in diesem Spiel, verglichen mit einem durchschnittlichen`, `gol attesi per ${lo} in questa partita rispetto alla media`)}</span></li>
            {scored > 0 && <li><b>{scored}</b><span>{tr(`${scored === 1 ? 'goal' : 'goals'} against ${them} already this season`, `${scored === 1 ? 'Tor' : 'Tore'} gegen ${them} bereits in dieser Saison`, `gol contro ${loro} già in questa stagione`)}</span></li>}
          </>
        ) : (
          <>
            <li><b>{num(m.conceded, 1)}</b><span>{tr(`goals ${us} would expect to concede. This rates the whole defence, not the goalkeeper alone.`, `erwartete Gegentore für ${us}. Das bewertet die ganze Abwehr, nicht nur den Torhüter.`, `gol subiti attesi per ${lo}. È un giudizio su tutta la difesa, non solo sul portiere.`)}</span></li>
            <li><b>{player.conceded ?? 0}</b><span>{tr(`conceded in ${plural(player.apps ?? 0, 'appearance')} this season`, `Gegentore in ${plural(player.apps ?? 0, 'Einsatz', 'Einsätzen')} in dieser Saison`, `subiti in ${plural(player.apps ?? 0, 'presenza', 'presenze')} in questa stagione`)}</span></li>
          </>
        )}
        <li><b>{percent(m.view.win)}</b><span>{tr(`chance that ${us} win the game`, `Chance, dass ${us} das Spiel gewinnt`, `probabilità che ${lo} vinca la partita`)}</span></li>
      </ul>
      <p className="soft small">{tr('Confidence', 'Sicherheit', 'Affidabilità')}: {({ high: tr('high', 'hoch', 'alta'), medium: tr('medium', 'mittel', 'media'), low: tr('low', 'niedrig', 'bassa') })[p.confidence ?? 'low']}. {tr('Appearances count the same whether a player starts or comes on late.', 'Einsätze zählen gleich, ob von Beginn an oder kurz vor Schluss.', 'Le presenze contano allo stesso modo, da titolare o a fine gara.')}</p>
    </div>
  )
}

function AllOpponents({ player, opponent, venue }: { player: Player; opponent: string; venue: Venue }) {
  const tip = useTip()
  const list = useRef<HTMLUListElement>(null)
  const rows = teams.filter((t) => t.id !== player.team).map((t) => ({ id: t.id, name: t.name, home: matchup(pairs, player, t.id, 'home').chance, away: matchup(pairs, player, t.id, 'away').chance })).sort((a, b) => b.home + b.away - a.home - a.away)
  const max = Math.max(...rows.map((r) => Math.max(r.home, r.away))) * 1.08
  useFlip(list, rows.map((r) => r.id).join())
  return (
    <ul className="opponents" ref={list}>
      {rows.map((r) => (
        <li key={r.id} data-key={r.id}>
          <a href={matchupHref(player.id, r.id, venue)} aria-current={r.id === opponent ? 'true' : undefined} {...tip(<><strong>{r.name}</strong><span className="tip-row">{tr('At home', 'Zu Hause', 'In casa')}<b>{percent(r.home)}</b></span><span className="tip-row">{tr('Away', 'Auswärts', 'In trasferta')}<b>{percent(r.away)}</b></span></>)}>
            <Crest team={r.id} /><span className="name">{r.name}</span>
            <span className="track" aria-hidden="true">
              <i className="bar" style={{ left: `${(Math.min(r.home, r.away) / max) * 100}%`, width: `${(Math.abs(r.home - r.away) / max) * 100}%` }} />
              <i className="mark open" style={{ left: `${(r.away / max) * 100}%` }} /><i className="mark" style={{ left: `${(r.home / max) * 100}%` }} />
            </span>
            <span className="num">{percent(r[venue])}</span>
          </a>
        </li>
      ))}
    </ul>
  )
}

export function Matchup({ args }: { args: string[] }) {
  const player = args[0] ? playerById[args[0]] : fallback
  const next = player && nextFixture(player.team)
  const opponent = args[1] ?? (next ? (next.home === player.team ? next.away : next.home) : teams.find((t) => t.id !== player?.team)!.id)
  const venue: Venue = args[2] === 'away' || args[2] === 'home' ? args[2] : next && next.away === player.team ? 'away' : 'home'
  const threats = useMemo(() => players
    .filter((p) => !p.left && !isKeeper(p) && p.team !== opponent && (p.apps ?? 0) >= 5)
    .map((p) => ({ p, m: matchup(pairs, p, opponent, venue) })).filter(({ m }) => m.kind === 'goals')
    .sort((a, b) => b.m.chance - a.m.chance).slice(0, 10), [opponent, venue])
  if (!player || !teamById[opponent] || opponent === player.team) return <Missing />
  const rival = teamById[opponent].name
  return (
    <>
      <header className="opening">
        <h1 tabIndex={-1}>{tr('Pick a player. Pick an opponent.', 'Wähle Spieler und Gegner', 'Scegli giocatore e avversario')}</h1>
        <p className="lead">{tr('See how likely they are to score, or keep a clean sheet, against any club in Serie A.', 'So hoch ist die Chance auf ein Tor oder ein Spiel ohne Gegentor, gegen jeden Klub der Serie A.', 'Scopri quanto è probabile che segni, o che non subisca gol, contro ogni club di Serie A.')}</p>
      </header>
      <div className="lab">
        <div className="lab-controls">
          <PlayerPicker player={player} onPick={(id) => go(id, playerById[id].team === opponent ? undefined : opponent, venue)} />
          <Choice label={tr('Venue', 'Spielort', 'Campo')} options={[['home', tr('Home', 'Heim', 'Casa')], ['away', tr('Away', 'Auswärts', 'Trasferta')]]} value={venue} onChange={(v) => go(player.id, opponent, v)} />
          <fieldset>
            <legend>{tr('Opponent', 'Gegner', 'Avversario')}</legend>
            <div className="clubs">
              {teams.filter((t) => t.id !== player.team).map((t) => (
                <button key={t.id} type="button" aria-pressed={t.id === opponent} onClick={() => go(player.id, t.id, venue)}><Crest team={t.id} />{t.name}</button>
              ))}
            </div>
          </fieldset>
        </div>
        <Result player={player} opponent={opponent} venue={venue} />
      </div>
      <div className="two">
        {player.projection.unavailable === undefined && (
          <section>
            <h2>{tr(`${player.name} against everyone`, `${player.name} gegen alle`, `${player.name} contro tutti`)}</h2>
            <p className="intro">{tr('Easiest opponents first. The filled circle is at home, the open one away.', 'Die leichtesten Gegner zuerst. Gefüllter Kreis: zu Hause, offener Kreis: auswärts.', 'Prima gli avversari più facili. Cerchio pieno: in casa, cerchio vuoto: in trasferta.')}</p>
            <AllOpponents player={player} opponent={opponent} venue={venue} />
          </section>
        )}
        <section>
          <h2>{tr(`Who troubles ${rival} most`, `Wer ${rival} am gefährlichsten wird`, `Chi è più pericoloso contro ${article(opponent, rival)}`)}</h2>
          <p className="intro">{tr(`The ten players in the league most likely to score against them when playing ${venue === 'home' ? 'at home' : 'away'}, with at least five appearances.`, `Die zehn Spieler der Liga mit der höchsten Torchance gegen diesen Klub, wenn sie ${venue === 'home' ? 'zu Hause' : 'auswärts'} spielen. Mindestens fünf Einsätze.`, `I dieci giocatori del campionato con più probabilità di segnare a questo club giocando ${venue === 'home' ? 'in casa' : 'in trasferta'}. Almeno cinque presenze.`)}</p>
          <ol className="threats">
            {threats.map(({ p, m }) => (
              <li key={p.id}><a href={matchupHref(p.id, opponent, venue)} aria-current={p.id === player.id ? 'true' : undefined}><Crest team={p.team} /><span className="name">{p.name}</span><small>{teamById[p.team].name}</small><span className="num">{percent(m.chance)}</span></a></li>
            ))}
          </ol>
        </section>
      </div>
    </>
  )
}
