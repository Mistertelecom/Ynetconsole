-- Salto SSH: o dispositivo é alcançado por dentro de uma conexão SSH com outro.
-- RESTRICT: excluir o salto deixaria a conexão indo direto, sem aviso.
ALTER TABLE devices ADD COLUMN jump_device_id TEXT REFERENCES devices (id) ON DELETE RESTRICT;

CREATE INDEX ix_devices_jump ON devices (jump_device_id);
