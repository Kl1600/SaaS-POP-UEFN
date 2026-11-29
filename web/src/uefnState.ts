import { useEffect, useState } from 'react'
import { api } from './api'
import { useApp } from './state'
import { tr } from './i18n/t'

/** Un relais connecté à la map (#603) : son PC, son propriétaire, l'état d'UEFN chez lui. */
/** `mine` : relais de la personne connectée ; ceux des autres membres ne reçoivent jamais ses actions (#795). */
export type Relais = { name: string; owner: string; uefn: string; project: string; app: string; mine?: boolean }
/** Votre PC et votre relais pour la map (#603, #795), `null` si votre POP Forge n'y est pas connecté. */
export type Appareil = { name: string; owner: string } | null

/** État du relais POP Forge pour la map courante, tenu à jour par le WebSocket. */
export function useUefnStatus() {
  const { map, subscribe } = useApp()
  const [s, setS] = useState<{ status: string; pending: number; project: string; stale: boolean; device: Appareil; relays: Relais[] }>({ status: 'offline', pending: 0, project: '', stale: false, device: null, relays: [] })
  useEffect(() => {
    if (!map) return
    const load = () => api.get(`/api/maps/${map.id}/uefn`).then(d => setS({ status: d.status, pending: d.pending, project: d.project, stale: !!d.stale, device: d.device ?? null, relays: d.relays ?? [] })).catch(() => {})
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
  relays.map(r => `${chezQui(r)} · ${r.uefn === 'connected' ? tr("UEFN ouvert") : tr("UEFN fermé")}${r.mine === false ? ` · ${tr("pas votre PC")}` : ''}`).join('\n')
