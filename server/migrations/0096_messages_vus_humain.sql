-- Messages d'agents dans POP Forge (#1142) : vu_at, lu par l'humain de l'agent destinataire (pop-up et icône des non
-- lus) ; read_at reste « lu par l'IA ». kind = 'force' : avis de libération forcée envoyé à l'agent (pas de pop-up).
ALTER TABLE agent_messages ADD COLUMN vu_at TEXT;
