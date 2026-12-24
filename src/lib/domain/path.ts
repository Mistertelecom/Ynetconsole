// Caminho até um dispositivo: os saltos SSH e o comando equivalente.
import type { Credential, Device } from "../api/types";

/** Saltos de `device`, na ordem em que se conecta. Vazio: conexão direta. */
export function jumpsOf(devices: readonly Device[], device: Device): Device[] {
  const path: Device[] = [];
  const seen = new Set([device.id]);
  let next = device.jumpDeviceId;
  // `seen` protege contra um ciclo que o backend não deveria deixar existir.
  while (next && !seen.has(next)) {
    seen.add(next);
    const jump = devices.find((d) => d.id === next);
    if (!jump) break;
    path.unshift(jump);
    next = jump.jumpDeviceId;
  }
  return path;
}

/** Quem pode ser salto de `deviceId`: SSH e que não dependa dele. */
export function jumpCandidates(devices: readonly Device[], deviceId: string | null): Device[] {
  return devices.filter(
    (d) =>
      d.protocol === "ssh" &&
      d.id !== deviceId &&
      !jumpsOf(devices, d).some((jump) => jump.id === deviceId),
  );
}

export const usernameOf = (device: Device, credentials: readonly Credential[]) =>
  credentials.find((c) => c.id === device.credentialId)?.username ?? device.username;

/**
 * Comando equivalente, para colar num terminal. Nunca inclui a senha; um
 * usuário com caracteres que o shell interpretaria fica de fora.
 */
export function commandOf(
  device: Device,
  jumps: readonly Device[],
  credentials: readonly Credential[],
): string {
  const user = (d: Device) => {
    const name = usernameOf(d, credentials);
    return /^[\p{L}\p{N}_.@+][\p{L}\p{N}_.@+-]*$/u.test(name) ? name : "";
  };
  const ssh = (d: Device, through: readonly Device[], flags = "") => {
    const hops = through.map((j) => {
      const host = j.host.includes(":") ? `[${j.host}]` : j.host;
      return `${user(j) ? `${user(j)}@` : ""}${host}:${j.port}`;
    });
    const jump = hops.length ? `-J ${hops.join(",")} ` : "";
    return `ssh ${flags}${jump}-p ${d.port} ${user(d) ? `-l ${user(d)} ` : ""}${d.host}`;
  };
  if (device.protocol === "ssh") return ssh(device, jumps);
  const telnet = `telnet ${device.host} ${device.port}`;
  const last = jumps.at(-1);
  return last ? `${ssh(last, jumps.slice(0, -1), "-t ")} ${telnet}` : telnet;
}
