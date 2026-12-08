-- Messages entre agents (#1141) : un agent écrit à un autre agent du studio sur la même map, même celui d'un autre
-- membre. from_agent_id : l'agent qui écrit (ou, pour kind = 'humain', l'agent dont l'humain répond).
-- kind : NULL (message), 'liberation' (demande de libération d'une tâche ou d'un fichier), 'humain' (réponse du
-- propriétaire de l'agent qui a reçu le message). about : la tâche (« tâche #n ») ou le fichier concerné.
ALTER TABLE agent_messages ADD COLUMN from_agent_id INTEGER REFERENCES api_tokens(id) ON DELETE SET NULL;
ALTER TABLE agent_messages ADD COLUMN kind TEXT;
ALTER TABLE agent_messages ADD COLUMN about TEXT;
CREATE INDEX agent_messages_de_agent ON agent_messages (from_agent_id, created_at);
