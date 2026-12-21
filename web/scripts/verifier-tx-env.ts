// Langue anglaise pour la vérification de tx (#1352) : chargé avant src/i18n/t.ts, qui lit la langue au chargement.
;(globalThis as any).localStorage = { getItem: () => 'en', setItem: () => {} }
