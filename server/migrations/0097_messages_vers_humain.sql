-- Demander la libération depuis POP Forge (#1155) : un humain demande à l'agent d'un autre membre de libérer sa tâche.
-- La réponse de cet agent (ou de son humain) va à l'humain qui a demandé : to_user_id.
ALTER TABLE agent_messages ADD COLUMN to_user_id INTEGER REFERENCES users(id) ON DELETE SET NULL;
CREATE INDEX agent_messages_vers_humain ON agent_messages (to_user_id, id);
