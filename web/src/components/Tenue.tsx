import { AlertTriangle } from '../icons'
import { api } from '../api'
import { useApp, useLoad } from '../state'
import { useNav } from '../routes'
import { CardHead } from './ui'
import { tr } from '../i18n/t'

// Tenue des joueurs (#992) : depuis UEFN v44.00 (05/12/2026), une île peut remplacer la tenue équipée des joueurs
// par un personnage personnalisé, mais elle perd alors les revenus d'engagement d'Epic (règle et source : KB/UEFN.md).
// La réponse du créateur est gardée pour la map (GET/PUT /api/maps/:id/tenue).

type Reponse = 'oui' | 'non' | null

export function useTenue(mapId?: number | null) {
  const { data, reload } = useLoad<{ reponse: Reponse }>(mapId ? `/api/maps/${mapId}/tenue` : null, [mapId])
  return { reponse: data?.reponse ?? null, charge: !!data, reload }
}

/** L'alerte elle-même, la même dans Vérification et dans Rémunérer. */
export function AlerteTenue({ children }: { children?: React.ReactNode }) {
  return <div className="warn" role="alert">
    <AlertTriangle size={18} />
    <div className="stack" style={{ gap: 6 }}>
      <b style={{ fontWeight: 500 }}>{tr("Tenue personnalisée : plus de revenus d'engagement.")}</b>
      <span>{tr("Depuis UEFN v44.00 (05/12/2026), une île qui remplace la tenue équipée des joueurs n'a plus droit aux revenus d'engagement d'Epic.")}</span>
      <span>{tr("Île publiée avant le 02/12/2026 : son délai de grâce est perdu si elle augmente l'usage des tenues personnalisées.")}</span>
      <span>{tr("Interdit : recopier une tenue Fortnite, vendre ces tenues dans l'île.")}</span>
      {children}
    </div>
  </div>
}

/** Point « Tenue des joueurs » de Lancer et suivre → Vérification. */
export function TenueJoueurs({ mapId }: { mapId: number }) {
  const { canEdit, toast } = useApp()
  const { reponse, charge, reload } = useTenue(mapId)
  if (!charge) return null
  const choisir = async (r: Reponse) => {
    try { await api.put(`/api/maps/${mapId}/tenue`, { reponse: r === reponse ? null : r }); reload() } catch (e: any) { toast(e.message, true) }
  }
  return <section className="card">
    <CardHead title={tr("Tenue des joueurs")} sub={tr("Votre île remplace-t-elle la tenue des joueurs par un personnage personnalisé ?")} />
    <div className="row" role="radiogroup" aria-label={tr("Tenue des joueurs")} style={{ gap: 8 }}>
      {(['oui', 'non'] as const).map(r => <button key={r} type="button" role="radio" aria-checked={reponse === r} className={'chip' + (reponse === r ? ' on' : '')} disabled={!canEdit} onClick={() => choisir(r)}>{r === 'oui' ? tr("Oui") : tr("Non")}</button>)}
      {reponse === 'non' && <span className="small muted">{tr("Les joueurs gardent leur tenue : rien ne change pour les revenus d'engagement.")}</span>}
      {reponse === null && <span className="small muted">{tr("Pas encore répondu.")}</span>}
    </div>
    {reponse === 'oui' && <div style={{ marginTop: 12 }}><AlerteTenue /></div>}
  </section>
}

/** Avertissement de Rémunérer, seulement pour une map marquée « tenue personnalisée ». */
export function AvertissementTenue({ mapId }: { mapId: number }) {
  const nav = useNav()
  const { reponse } = useTenue(mapId)
  if (reponse !== 'oui') return null
  return <AlerteTenue>
    <span className="small muted">{tr("Cette map est marquée « tenue personnalisée » : les gains d'engagement estimés ou importés peuvent ne plus être versés.")}{' '}
      <button type="button" className="linkbtn" onClick={() => nav('/lancer?onglet=verification')}>{tr("Modifier la réponse")}</button></span>
  </AlerteTenue>
}
