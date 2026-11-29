import { useEffect, useState } from 'react'
import { api } from './api'
import { useApp } from './state'
import { tr } from './i18n/t'

/** Un relais connecté à la map (#603) : son PC, son propriétaire, l'état d'UEFN chez lui. */
export type Relais = { name: string; owner: string; uefn: string; project: string; app: string }
/** PC et membre du relais qui représente la map (#603), `null` sans relais connecté. */
export type Appareil = { name: string; owner: string } | null
/** Alerte Lore de la map (#786) : plusieurs PC, PC en retard, révisions différentes, réservation trop longue. */
export type AlerteLore = { level: 'info' | 'warn'; kind: string; text: string }

/** État du relais POP Forge pour la map courante, tenu à jour par le WebSocket. */
export function useUefnStatus() {
  const { map, subscribe } = useApp()
  const [s, setS] = useState<{ status: string; pending: number; project: string; stale: boolean; device: Appareil; relays: Relais[]; lore_alerts: AlerteLore[] }>({ status: 'offline', pending: 0, project: '', stale: false, device: null, relays: [], lore_alerts: [] })
  useEffect(() => {
    if (!map) return
    const load = () => api.get(`/api/maps/${map.id}/uefn`).then(d => setS({ status: d.status, pending: d.pending, project: d.project, stale: !!d.stale, device: d.device ?? null, relays: d.relays ?? [], lore_alerts: d.lore_alerts ?? [] })).catch(() => {})
    load()
    return subscribe(m => { if (m.t === 'uefn' && (m.what === 'status' || m.what === 'journal')) load() })
  }, [map?.id])
  return s
}

export const STATUS_LABEL: Record<string, string> = { connected: tr("UEFN connecté"), closed: tr("UEFN fermé"), offline: tr("UEFN déconnecté"), unlinked: tr("Aucun projet UEFN relié") }

/** « PC-A (Alice) » : sur quel PC et pour quel membre la map est reliée (#603). */
export const chezQui = (d: { name?: string; owner?: string } | null | undefined) =>
  !d ? '' : d.owner ? `${d.name || tr("PC inconnu")} (${d.owner})` : (d.name || tr("PC inconnu"))

/** Les relais connectés, un par ligne, pour une bulle d'aide. */
export const listeRelais = (relays: Relais[]) =>
  relays.map(r => `${chezQui(r)} · ${r.uefn === 'connected' ? tr("UEFN ouvert") : tr("UEFN fermé")}`).join('\n')
