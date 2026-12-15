# Quick Share discovery troubleshooting

Viloja advertises itself as a Quick Share receiver using the Quick Share mDNS service. A phone and computer should be on the same local network; guest Wi-Fi, client isolation, VPN routing, or multicast filtering can prevent discovery.

## What was fixed in Viloja

Issue [#57](https://github.com/SakibShahariar/Viloja/issues/57) tracked a startup visibility bug in the vendored mDNS server. It read the initial `Visible` state but did not apply it immediately. Because the watch receiver could be cloned after the initial value was published, no initial change notification was guaranteed. The mDNS service could remain unregistered until another visibility event.

The startup path now registers the service immediately when its initial state is `Visible` or `Temporarily`. This is a source-level fix; it still needs validation with a real Android phone.

## Fedora checks

First, identify the zone assigned to the Wi-Fi interface:

```sh
firewall-cmd --get-active-zones
```

Inspect that zone (replace `ZONE` with the active zone name):

```sh
firewall-cmd --zone=ZONE --list-all
```

Quick Share uses multicast DNS on UDP port 5353. If the active zone does not allow the `mdns` service, test it temporarily:

```sh
sudo firewall-cmd --zone=ZONE --add-service=mdns
```

Retry discovery from the phone. If that changes nothing, remove the temporary rule:

```sh
sudo firewall-cmd --zone=ZONE --remove-service=mdns
```

If enabling mDNS fixes discovery, make the rule permanent only for the trusted home-LAN zone:

```sh
sudo firewall-cmd --permanent --zone=ZONE --add-service=mdns
sudo firewall-cmd --reload
```

Do not blindly open a broad TCP port range. Viloja currently asks the OS for a dynamically assigned TCP listening port and advertises that port in mDNS. The receiving connection must also be allowed by the active firewall zone. Fedora workstation zones may already allow high ephemeral ports; inspect `--list-all` rather than assuming. A future packaging/integration improvement should use a deliberate fixed port or a narrowly scoped firewall service before offering automatic firewall configuration.

## Network conditions

- Keep the phone and Fedora computer on the same non-guest Wi-Fi/LAN.
- Temporarily disable VPNs on either device for the test.
- Check that the router does not enable wireless client/AP isolation.
- Keep the phone's Quick Share screen open and the computer awake.
- Do not use a public or untrusted network for broad firewall exceptions.

## Capture useful diagnostics

Run these commands while Viloja is open:

```sh
systemctl is-active firewalld
firewall-cmd --get-active-zones
firewall-cmd --get-services
ss -ltnp
```

For mDNS visibility, if `avahi-browse` is installed:

```sh
avahi-browse -rt _FC9F5ED42C8A._tcp
```

A Viloja service entry indicates that the local mDNS daemon can see the advertisement. No entry points to service registration, multicast, or firewall/network configuration. An entry visible on Fedora but not on Android points toward Wi-Fi client isolation, phone-side discovery state, or multicast filtering between clients.

Do not post full diagnostic output publicly without reviewing it; it may contain device names, local IP addresses, interface names, and process details.

## Validation still required

- Confirm the Viloja service appears in an mDNS browser immediately after startup.
- Confirm Android Quick Share lists Viloja as a receiving target.
- Send a small file from Android and approve it in Viloja.
- Confirm the file is finalized in the configured receiving folder.
- Repeat with firewalld enabled in the actual active zone.
