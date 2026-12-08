// Mode travail automatique des agents (#1064). Le pilote tourne dans Forge tant que le mode est activé pour la map :
// toutes les 4 s, il confie la tâche suivante aux agents en direct qui n'ont plus rien, puis démarre un agent de plus
// (un à la fois, au rythme de l'avancée) tant qu'il reste des tâches prenables et qu'on est sous la limite. Il attend
// UEFN quand il n'est pas relié, et s'arrête seul quand il n'y a plus rien à prendre ni personne au travail.
// Seulement les tâches de l'humain ou de personne, et ses propres agents (ceux que Forge fait tourner sur ce PC).
import { useEffect, useRef } from 'react'
import { useApp } from '../state'
import { api } from '../api'
import { tr } from '../i18n/t'
import { codeEtat } from '../forgeEtat'
import { IA_DIRECTES, confierDirect, consigneTache, numeroLibre, ouvrirClaudeDirect } from './ForgeAgents'
import { LIMITE_MAX, LIMITE_MIN, activerModeAuto, changerLimite, changerStatutAuto, lireLimite, modeAutoActif, useModeAuto } from '../modeAutoEtat'

type Invoke = <T = any>(cmd: string, args?: Record<string, unknown>) => Promise<T>

/** Tâches qu'un agent peut prendre : à faire, tenues par personne, dépendances finies, à moi ou à personne. */
export function prenables(taches: any[], agents: any[], moi: number | undefined): any[] {
  const tenues = new Set<number>()
  for (const a of agents) {
    if (a.task?.number && a.task.status !== 'done') tenues.add(a.task.number)
    for (const x of a.attribuees ?? []) tenues.add(x.number)
  }
  const faite = (n: number) => taches.find(t => t.number === n)?.status === 'done'
  return taches.filter(t => t.status === 'todo' && !tenues.has(t.number) && (t.deps ?? []).every(faite)
    && (t.assignee_id == null || t.assignee_id === moi))
}
/** Un agent travaille s'il tient une tâche pas finie ou en a une attribuée. */
const occupe = (a: any) => (a.task?.number && a.task.status !== 'done') || (a.attribuees?.length ?? 0) > 0

export function PiloteAuto({ mapId, invoke, etat }: { mapId: number; invoke: Invoke; etat: string }) {
  const app0 = useApp()
  const appRef = useRef(app0)
  appRef.current = app0
  const etatRef = useRef(etat)
  etatRef.current = etat
  const enCours = useRef(false)
  const tour = async () => {
    if (!modeAutoActif(mapId) || enCours.current) return
    enCours.current = true
    const app = appRef.current
    try {
      if (codeEtat(etatRef.current) !== 'connecte') { changerStatutAuto(mapId, { code: 'uefn' }); return }
      const [agents, brut, qs, vivants] = await Promise.all([
        api.get<any[]>(`/api/maps/${mapId}/agents`),
        api.get<any>(`/api/maps/${mapId}/tasks`),
        api.get<{ questions: any[] }>(`/api/maps/${mapId}/questions`),
        invoke<number[]>('direct_actifs').then(l => Array.isArray(l) ? l : []).catch(() => [] as number[]),
      ])
      if (!modeAutoActif(mapId)) return
      const taches: any[] = Array.isArray(brut) ? brut : brut?.tasks ?? []
      const libresTaches = prenables(taches, agents, app.me?.user.id)
      const enDirect = agents.filter(a => vivants.includes(a.id))
      const attendent = new Set((qs?.questions ?? []).filter(q => q.author === 'ia' && !q.answer).map(q => q.agent_id))
      const libres = enDirect.filter(a => !occupe(a) && !attendent.has(a.id))
      const auTravail = enDirect.filter(occupe)
      const confier = async (agent: number, t: any) => {
        await api.post(`/api/maps/${mapId}/agents/${agent}/assign`, { number: t.number })
        // L'agent n'a plus de tâche (#1126) : nouvelle session Claude, sauf s'il garde la même.
        await confierDirect(invoke, agent, consigneTache(app.map?.name ?? '', t), true)
      }
      // 1. Les agents qui ont fini reçoivent la tâche suivante.
      let i = 0
      for (const a of libres) {
        const t = libresTaches[i]
        if (!t) break
        i++
        await confier(a.id, t)
      }
      const travaillent = auTravail.length + i
      // 2. Un agent de plus, un seul par tour, tant qu'il reste du travail et de la place.
      const t = libresTaches[i]
      // La limite compte tous les agents ouverts, y compris ceux en pause sur une question.
      if (t && enDirect.length < lireLimite()) {
        const outils: any[] = await invoke<any[]>('outils_ia').then(l => Array.isArray(l) ? l : []).catch(() => [])
        const choix = Object.entries(IA_DIRECTES).find(([, c]) => outils.find(o => o.id === c.outil && o.lancable))
        if (!choix) { changerStatutAuto(mapId, { code: 'aucune_ia' }); return }
        const [nom, c] = choix
        const id = await ouvrirClaudeDirect(mapId, app.map?.name ?? '', invoke, tr("{0} · agent {1}", [nom, numeroLibre(agents, nom, vivants)]), c.outil, c.kind ?? c.outil)
        await confier(id, t)
        changerStatutAuto(mapId, { code: 'travail', texte: tr("{0} démarré sur #{1}.", [nom, t.number]) })
        return
      }
      // 3. Plus rien à prendre et personne au travail : on ferme les agents sans tâche et on s'arrête.
      if (!libresTaches.length && travaillent === 0 && attendent.size === 0) {
        for (const a of libres) {
          await invoke('direct_fermer', { agent: a.id }).catch(() => {})
          if (a.forge) await api.del(`/api/tokens/${a.id}`).catch(() => {})
        }
        activerModeAuto(mapId, false)
        changerStatutAuto(mapId, { code: 'fini' })
        app.toast(tr("Plus aucune tâche à prendre : le travail automatique s'est arrêté."))
        return
      }
      changerStatutAuto(mapId, { code: 'travail', texte: tr("{0} agent(s) au travail, {1} tâche(s) prenable(s).", [travaillent, Math.max(0, libresTaches.length - i)]) })
    } catch (e: any) {
      changerStatutAuto(mapId, { code: 'erreur', texte: String(e?.message ?? e) })
    } finally { enCours.current = false }
  }
  useEffect(() => { const h = setInterval(tour, 4000); return () => clearInterval(h) }, [mapId, invoke])
  return null
}

/** Bouton « Travail automatique » (marche / arrêt), limite d'agents et ce que fait le mode auto. */
export function BoutonModeAuto({ mapId }: { mapId: number }) {
  const app = useApp()
  const { actif, statut, limite } = useModeAuto(mapId)
  const texte = !actif ? (statut.code === 'fini' ? tr("Arrêté : plus aucune tâche à prendre.") : tr("Les agents s'arrêtent à la fin de leur tâche."))
    : statut.code === 'uefn' ? tr("En attente d'UEFN : rien ne démarre tant qu'UEFN n'est pas relié à POP.")
    : statut.code === 'aucune_ia' ? tr("Aucune IA installée sur ce PC pour démarrer un agent (Claude, Codex, Cursor ou Gemini).")
    : statut.code === 'erreur' ? tr("Erreur : {0}", [statut.texte ?? ''])
    : statut.texte ?? tr("Démarrage…")
  return <div className="forge-auto" role="group" aria-label={tr("Travail automatique")}>
    <button className={'btn' + (actif ? ' pri' : '')} aria-pressed={actif} disabled={!app.canEdit} onClick={() => activerModeAuto(mapId, !actif)}>
      {actif ? tr("Arrêter le travail automatique") : tr("Travail automatique")}
    </button>
    <label className="small muted forge-auto-limite">{tr("Agents en même temps")}
      <select className="field" value={limite} onChange={e => changerLimite(Number(e.target.value))} aria-label={tr("Agents en même temps")}>
        {Array.from({ length: LIMITE_MAX - LIMITE_MIN + 1 }, (_, k) => LIMITE_MIN + k).map(n => <option key={n} value={n}>{n}</option>)}
      </select>
    </label>
    <span className={'small forge-auto-statut' + (actif && statut.code !== 'travail' ? ' alerte' : ' muted')} role="status">{texte}</span>
  </div>
}
