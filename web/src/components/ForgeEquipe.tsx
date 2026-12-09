import { useEffect, useState, type ReactNode } from 'react'
import { ago, api } from '../api'
import { useApp, useLive, useLoad } from '../state'
import { tr, txAction } from '../i18n/t'
import StudioScene, { activiteAgent, activiteHumaine, iaActive, nomAgent } from './StudioScene'
import { AiLogo } from './AiLogo'
import { MODES, ModeAgent, modeAgent } from './ModeAgent'
import { etape } from './EtapesTache'
import { ProchaineTache } from './ProchaineTache'
import type { QuestionIA } from './QuestionsIA'

// Section Équipe de Forge (#609) : qui est connecté à la map, humains (présence du WebSocket) et IA (dernier outil
// MCP), sur quelle tâche chacun travaille et ce qu'il fait. Même correspondance d'activités que la scène du studio
// (#176), en liste sobre, sous la scène du studio (#624). Aucune donnée inventée : seulement les vraies présences et les vrais agents de la map.

const LIBELLE: Record<string, string> = {
  code: tr("code"), compile: tr("compile"), teste: tr("teste en jeu"), construit: tr("construit le niveau"), envoie: tr("envoie dans Lore"),
  planifie: tr("planifie"), dessine: tr("au tableau"), pilote: tr("pilote le lancement"), pause: tr("en pause"), studio: tr("au studio"),
}
/** Heure SQLite UTC (« 2026-11-28 10:00:00 ») → date. */
const date = (s: string) => new Date(s.replace(' ', 'T') + 'Z')
const initiales = (n: string) => n.split(/\s+/).map(x => x[0] ?? '').join('').slice(0, 2).toUpperCase()
const JOUR = 24 * 3600_000

type Tache = { number: number; title: string }


/** Résumé du journal en une ligne (#1109) : « Acteur · option X : a → b ; Acteur · option Y : … » devient
 *  « Acteur : 2 réglages » ; des actions sur plusieurs acteurs, « la première + N autres ». */
export function resumeAction(s: string): string {
  const parts = txAction(s).split(' ; ')
  if (parts.length < 2) return parts[0]
  const acteurs = parts.map(p => p.includes(' · ') ? p.split(' · ')[0] : null)
  if (acteurs[0] && acteurs.every(x => x === acteurs[0])) return tr("{0} : {1} réglages", [acteurs[0], parts.length])
  return tr("{0} + {1} autres", [parts[0], parts.length - 1])
}

export function ForgeEquipe({ mapId, ouvrir, demarrerAgent, voirQuestion, agents: pageAgents }: { mapId: number; ouvrir: (chemin: string) => void; demarrerAgent?: () => void
  /** #1124 : ouvre la discussion d'un agent sur sa question, depuis la scène. */
  voirQuestion?: (q: QuestionIA) => void
  /** Studio de Forge simple (#1169) : la page Agents, sous la scène ; la liste des IA actives n'est plus utile (leurs postes y sont). */
  agents?: ReactNode }) {
  const app = useApp()
  const { data: agents, reload: relireAgents } = useLoad<any[]>(`/api/maps/${mapId}/agents`, [mapId])
  const { data: taches, reload: relireTaches } = useLoad<any[]>(`/api/maps/${mapId}/tasks`, [mapId])
  useLive(['agent', 'ai'], relireAgents)
  useLive(['tasks'], relireTaches)
  // Le dernier outil d'une IA n'est pas poussé en direct : on relit les agents toutes les 10 s (comme #176).
  useEffect(() => { const i = setInterval(relireAgents, 10_000); return () => clearInterval(i) }, [relireAgents])

  // Fiche dépliée d'un agent (#1109) : un clic sur sa carte.
  const [fiche, setFiche] = useState<number | null>(null)
  const moi = app.me?.user.id
  const enCours = (uid: number): Tache[] => (taches ?? []).filter(t => t.status === 'doing' && t.assignee_id === uid)
  const vus = new Set<number>()
  const humains = (app.presence ?? []).filter(p => !vus.has(p.uid) && vus.add(p.uid))
  if (app.me && !humains.some(h => h.uid === moi)) humains.unshift({ uid: app.me.user.id, name: app.me.user.name, place: '', page: '' })
  humains.sort((a, b) => (a.uid === moi ? -1 : b.uid === moi ? 1 : a.name.localeCompare(b.name)))
  // Actives : appel MCP depuis moins de 10 min ; « actives récemment » : de 10 min à 24 h, à part et grisées (#645).
  const recentes = (agents ?? []).filter(a => a.last_used && Date.now() - date(a.last_used).getTime() < JOUR)
  const ias = recentes.filter(a => iaActive(a.last_used, a.fini))
  const passees = recentes.filter(a => !iaActive(a.last_used, a.fini))
  // Tâches que mes agents tiennent (#660) : réservées (claim_task) ou attribuées, pas encore faites. /agents ne renvoie
  // que mes agents : les IA des autres membres restent invisibles.
  const reservee = (a: any): Tache | null => a.task && a.task.status !== 'done' ? a.task : null
  const deMesAgents: { t: Tache; agent: any }[] = []
  for (const a of agents ?? []) for (const t of [reservee(a), ...(a.attribuees ?? [])]) {
    if (t && !deMesAgents.some(x => x.t.number === t.number)) deMesAgents.push({ t, agent: a })
  }

  const signe = async (uid: number) => {
    try { await api.post(`/api/maps/${mapId}/ping`, { uid }); app.toast(tr("Signe envoyé")) } catch (e: any) { app.toast(e.message, true) }
  }
  const lienTache = (t: Tache) => (
    <button key={t.number} className="linkbtn small" onClick={() => ouvrir(`/taches?q=%23${t.number}`)}>#{t.number} {t.title}</button>
  )

  const ligneIA = (a: any, passee: boolean) => {
    const act = activiteAgent(a)
    const ouverte = fiche === a.id
    const basculer = () => setFiche(f => f === a.id ? null : a.id)
    const mode = MODES.find(m => m[0] === modeAgent(a.scope))?.[1]
    const role = a.orchestrator ? tr("Orchestrateur") : a.role === 'relecteur' ? tr("Relecteur") : null
    const tache = reservee(a) as (Tache & { step?: string }) | null
    // Dernière action : résumée en une ligne, le détail complet en infobulle et dans la fiche (#1109).
    const action = a.last_action ? <span title={txAction(a.last_action)}>{resumeAction(a.last_action)}{a.last_action_at ? ' ' + tr("({0})", [ago(a.last_action_at)]) : ''}</span> : null
    return (
      <div key={'a' + a.id} className={'equipe-ligne equipe-ia' + (passee ? ' passee' : '') + (ouverte ? ' ouverte' : '')}
        role="button" tabIndex={0} aria-expanded={ouverte} title={tr("Ouvrir la fiche de l’agent")}
        onClick={basculer} onKeyDown={e => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); basculer() } }}>
        <span className={'equipe-avatar' + (passee ? ' pause' : '')}><AiLogo kind={a.kind} size={20} />{!passee && <i className="equipe-point" title={tr("en ligne")} />}</span>
        <div className="equipe-corps">
          <div>
            <b style={{ fontWeight: 500 }}>{nomAgent(a.owner, a.id)}</b> <span className="equipe-pastille">{tr("IA")}</span>{' '}
            <span className={'equipe-pastille' + (a.forge ? '' : ' externe')} title={a.forge ? tr("Lancé depuis POP Forge (+ Terminal)") : tr("Connecté depuis l’app de l’IA ou un terminal, hors de POP Forge")}>{a.forge ? tr("POP Forge") : tr("hors de Forge")}</span>
            <span className="small muted"> · {[a.name, mode, role, tr("{0} appels", [a.calls ?? 0])].filter(Boolean).join(' · ')}</span>
          </div>
          <div className="small muted">
            {passee ? (action ?? tr("Aucune action UEFN")) : <>{LIBELLE[act]}{action && <> · {action}</>}</>} · {tr("dernier appel {0}", [ago(a.last_used)])}
          </div>
          <div className="equipe-taches" onClick={e => e.stopPropagation()}>
            {tache ? <>{lienTache(tache)}{tache.step && <span className="small muted">{etape(tache.step)}</span>}</>
              : a.attribuees?.length ? <><span className="small muted">{tr("Attribuée :")}</span> {a.attribuees.map(lienTache)}</>
              : a.question ? <span className="small" title={a.question}>{tr("Attend votre réponse : « {0} »", [a.question])}</span>
              : <span className="small muted">{a.forge ? tr("Aucune tâche réservée") : tr("Aucune tâche réservée : il agit sur demande directe, depuis l’app de l’IA")}</span>}
            {/* Agent de Forge sans tâche (#1133) : la prochaine tâche disponible, à lui confier d'un clic. */}
            {a.forge && !passee && !tache && !a.attribuees?.length && !a.question && modeAgent(a.scope) !== 'off'
              && <ProchaineTache mapId={mapId} agent={a.id} nom={nomAgent(a.owner, a.id)} apres={relireAgents} />}
          </div>
          {ouverte && <div className="equipe-fiche small" onClick={e => e.stopPropagation()}>
            {a.last_tool && <div>{tr("Dernier outil : {0} · {1}", [a.last_tool, ago(a.last_used)])}</div>}
            {a.last_action && <div><span className="muted">{tr("Dernière action UEFN en détail")}</span>{txAction(a.last_action).split(' ; ').map((p, i) => <div key={i}>{p}</div>)}</div>}
            {tache && a.question && <div>{tr("Attend votre réponse : « {0} »", [a.question])}</div>}
            <ModeAgent mapId={mapId} a={{ id: a.id, name: nomAgent(a.owner, a.id), scope: a.scope }} apres={relireAgents} />
          </div>}
        </div>
      </div>
    )
  }

  if (!agents || !taches) return null
  const nH = humains.length, nIA = ias.length
  return (
    <div className={'stack' + (pageAgents ? ' studio-fusion' : '')} style={{ gap: 18 }}>
      <StudioScene mapId={mapId} ouvrir={ouvrir} demarrerAgent={demarrerAgent} voirQuestion={voirQuestion} />
      {pageAgents}
      <section className="card equipe">
        <h3 className="equipe-titre">{tr("Membres")}</h3>
        {humains.map(h => {
          const ts = enCours(h.uid)
          const parAgents = h.uid === moi ? deMesAgents.filter(x => !ts.some(t => t.number === x.t.number)) : []
          const forge = h.page?.startsWith('forge-')
          return (
            <div key={'u' + h.uid} className="equipe-ligne">
              <span className="equipe-avatar">{initiales(h.name)}<i className="equipe-point" title={tr("en ligne")} /></span>
              <div className="equipe-corps">
                <div><b style={{ fontWeight: 500 }}>{h.name}</b>{h.uid === moi && <span className="small muted"> · {tr("vous")}</span>}</div>
                <div className="small muted">
                  {forge ? h.place : LIBELLE[activiteHumaine(h.page)] + (h.place ? ` · ${h.place}` : '')}
                </div>
                <div className="equipe-taches">
                  {ts.map(lienTache)}
                  {/* Agent hors ligne qui tient encore la tâche (#670) : grisé, avec depuis quand. */}
                  {parAgents.map(({ t, agent }) => {
                    const absent = !iaActive(agent.last_used, agent.fini)
                    return <span key={'g' + t.number} style={absent ? { opacity: 0.55 } : undefined}>{lienTache(t)}<span className="small muted"> · {tr("Agent #{0}", [agent.id])}{absent && ' · ' + (agent.last_used ? tr("agent hors ligne · dernier appel {0}", [ago(agent.last_used)]) : tr("agent jamais connecté"))}</span></span>
                  })}
                  {!ts.length && !parAgents.length && <span className="small muted">{tr("Aucune tâche en cours")}</span>}
                </div>
              </div>
              {h.uid !== moi && <button className="btn" onClick={() => signe(h.uid)}>{tr("Faire signe")}</button>}
            </div>
          )
        })}
        {nH === 1 && <p className="small muted" style={{ margin: '6px 0 0' }}>{tr("Personne d'autre n'est connecté à cette map pour l'instant.")}</p>}
      </section>
      {pageAgents ? passees.length > 0 && <section className="card equipe">
        <h3 className="equipe-titre">{tr("Actives récemment")}</h3>
        {passees.map(a => ligneIA(a, true))}
      </section>
      : <section className="card equipe">
        <h3 className="equipe-titre">{tr("IA")}</h3>
        {ias.map(a => ligneIA(a, false))}
        {nIA === 0 && <p className="small muted" style={{ margin: 0 }}>{passees.length ? tr("Aucune IA ne travaille sur cette map en ce moment.") : tr("Aucune IA n'a travaillé sur cette map depuis 24 h.")}</p>}
        {passees.length > 0 && <>
          <h4 className="equipe-sous-titre">{tr("Actives récemment")}</h4>
          {passees.map(a => ligneIA(a, true))}
        </>}
      </section>}
    </div>
  )
}
