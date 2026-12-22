"""Black-box checks for two disposable Android emulators using only synthetic credentials."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time
from xml.etree import ElementTree

from lotsofus import Client

APP = 'org.lotsofus.lotsofus'


def fixture(second):
    """Return a public BIP39 interoperability fixture selected by second."""
    return ' '.join((['zoo'] * 23 + ['vote']) if second else (['abandon'] * 23 + ['art']))


def center(node):
    """Return the integer tap coordinates at the center of the node."""
    x1, y1, x2, y2 = map(int, re.findall(r'\d+', node.get('bounds')))
    return str((x1 + x2) // 2), str((y1 + y2) // 2)


class MissingControl(RuntimeError):
    """Signal an expired UI wait without exposing field contents."""


class Phone:
    """Control only one explicitly identified disposable emulator."""

    def __init__(self, adb, serial, version):
        """Validate adb, serial and the installed version before any UI input."""
        if not re.fullmatch(r'emulator-[0-9]{4,5}', serial):
            raise ValueError('Emulators only')
        self.adb = [str(Path(adb).resolve(strict=True)), '-s', serial]
        if self.run('shell', 'getprop', 'ro.kernel.qemu').strip() != '1':
            raise RuntimeError('Expected an Android emulator')
        if 'versionName=' + version + '\n' not in self.run('shell', 'dumpsys', 'package', APP):
            raise RuntimeError('Unexpected app version')

    def run(self, *args, data=None):
        """Run adb with args and optional private stdin data. Return stdout or fail without logging device output."""
        result = subprocess.run(self.adb + list(args), capture_output=True, input=data, timeout=180, text=True, encoding='utf-8')
        if result.returncode:
            raise RuntimeError('Android command failed')
        return result.stdout

    def open(self, cold=False):
        """Bring Messenger to the foreground after optionally requesting a cold launch."""
        if cold:
            self.run('shell', 'am', 'force-stop', APP)
        self.run('shell', 'am', 'start', '-W', '-n', APP + '/.MainActivity')
        time.sleep(2)

    def controls(self):
        """Return transient controls for this app. Never store UI trees or print their contents."""
        xml = self.run('exec-out', 'uiautomator', 'dump', '/dev/tty')
        end = xml.rfind('</hierarchy>')
        if end == -1:
            return []
        tree = ElementTree.fromstring(xml[xml.index('<?xml'):end + len('</hierarchy>')])
        return [n for n in tree.iter('node') if n.get('package') == APP]

    def swipe(self):
        """Scroll down by half a display to expose the next controls."""
        width, height = map(int, re.findall(r'(\d+)x(\d+)', self.run('shell', 'wm', 'size'))[-1])
        x = str(width // 2)
        self.run('shell', 'input', 'swipe', x, str(height * 3 // 4), x, str(height // 4), '550')
        time.sleep(0.7)

    def find(self, label, *, scroll=False, editor=False, timeout=45):
        """Return a control matching label or an editor. Optionally scroll and bound the wait by timeout seconds."""
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            nodes = self.controls()
            for node in nodes:
                if editor and node.get('class') != 'android.widget.EditText':
                    continue
                labels = '\n'.join(node.get(key, '') for key in ('text', 'content-desc', 'hint'))
                if label is None or label in labels.splitlines():
                    return node
            if scroll and nodes:
                self.swipe()
            time.sleep(0.6)
        raise MissingControl('Expected control unavailable')

    def tap(self, node):
        """Tap node once and wait for its route transition."""
        self.run('shell', 'input', 'tap', *center(node))
        time.sleep(1)

    def press(self, label, scroll=False):
        """Press the label after optional scroll and wait for the UI to settle."""
        self.tap(self.find(label, scroll=scroll))

    def type(self, text):
        """Send restricted synthetic text to a focused field over stdin without shell interpolation."""
        if not re.fullmatch(r'[a-zA-Z0-9 ./:-]+', text):
            raise ValueError('Unsupported fixture')
        chunks = [text[i:i + 8].replace(' ', '%s') for i in range(0, len(text), 8)]
        script = '; sleep 0.4; '.join('input text ' + part for part in chunks)
        self.run('shell', '-T', data=script + '; exit 0')
        time.sleep(5)

    def hide_keyboard(self):
        """Close a visible soft keyboard without popping the current route."""
        if 'mInputShown=true' in self.run('shell', 'dumpsys', 'input_method'):
            self.back()

    def back(self):
        """Send Android Back once and wait for navigation."""
        self.run('shell', 'input', 'keyevent', '4')
        time.sleep(1)

    def enter_fixture(self, second):
        """Return whether the fixture selected by second was accepted before saving a device."""
        self.open(cold=True)
        self.find('Your nickname')
        print('Fresh install confirmed', flush=True)
        self.press('Restore account', scroll=True)
        editor = self.find(None, editor=True)
        button = self.find('Restore')
        self.tap(editor)
        time.sleep(2)
        self.type(fixture(second))
        self.run('shell', 'input', 'keyevent', '66')
        time.sleep(3)
        self.tap(button)
        time.sleep(3)
        # Clear any unfinished recovery editor before resuming UI inspection.
        self.run('shell', 'input', 'keyevent', '3')
        time.sleep(2)
        self.open()
        try:
            self.find('Account restored', timeout=20)
        except MissingControl:
            return False
        return True

    def restore(self, second):
        """Restore the public fixture selected by second. Allow one retry before saving the device."""
        if not self.enter_fixture(second):
            print('Retrying interrupted fixture entry', flush=True)
            if not self.enter_fixture(second):
                raise RuntimeError('Fixture entry failed twice')
        self.press('Remember this device', scroll=True)
        self.find('Chats')

    def edit(self, text, label=None, scroll=False):
        """Fill the editor selected by label with synthetic text after an optional scroll."""
        self.tap(self.find(label, editor=True, scroll=scroll))
        self.type(text)
        self.hide_keyboard()

    def add_contact(self, card):
        """Verify and save the synthetic contact card without any endpoint."""
        self.press('Contacts')
        self.press('Add contact')
        self.edit(card)
        self.press('Verify')
        self.press('Save contact')
        self.find('Address book')
        print('Contact saved', flush=True)

    def thread(self, account):
        """Open the saved contact for account using the locally formatted public ID."""
        self.press('Contacts')
        self.press(account[:8] + '…' + account[-6:])
        self.find(None, editor=True)

    def send(self, body, name=None):
        """Submit synthetic body and set the fresh journal nickname to name when prompted."""
        self.edit(body)
        self.press('Send')
        if name is not None:
            self.edit(name)
            self.press('Send')
        if self.find(body).get('class') == 'android.widget.EditText':
            raise RuntimeError('Message remains in composer')
        self.press("Back")

    def start_network(self, endpoint):
        """Start the one pinned startup endpoint. Return monotonic time just before consent."""
        self.press('Settings')
        self.press('Peer network', scroll=True)
        self.edit(endpoint, scroll=True)
        start = self.find('Start network', scroll=True)
        began = time.monotonic()
        self.tap(start)
        return began

    def stop(self):
        """End only this disposable app process while preserving the encrypted device."""
        self.run('shell', 'am', 'force-stop', APP)

    def radios(self, wifi, data):
        """Set the temporary emulator wifi and data radios for an isolated handover check."""
        for radio, enabled in [('wifi', wifi), ('data', data)]:
            self.run('shell', 'svc', radio, 'enable' if enabled else 'disable')

    def transport(self):
        """Return the default Android transport, NONE when offline or UNKNOWN on malformed diagnostics."""
        networks = self.run('shell', 'dumpsys', 'connectivity')
        active = re.search(r'Active default network: (none|\d+)\b', networks)
        if active is None:
            return 'UNKNOWN'
        if active.group(1) == 'none':
            return 'NONE'
        pattern = r'^\s*NetworkAgentInfo\{network\{' + active.group(1) + r'\}.*?Transports: ([A-Z]+)'
        route = re.search(pattern, networks, re.MULTILINE)
        return route.group(1) if route else 'UNKNOWN'

    def offline(self):
        """Return whether Android explicitly reports no default network."""
        return self.transport() == 'NONE'

    def has_mobile_route(self):
        """Return whether Android selects cellular data within eight seconds."""
        end = time.monotonic() + 8
        while time.monotonic() < end:
            if self.transport() == 'CELLULAR':
                return True
            time.sleep(0.5)
        return False

    def battery(self):
        """Return the virtual battery percentage without device identifiers."""
        state = self.run('shell', 'dumpsys', 'battery')
        return int(re.search(r'level:\s*(\d+)', state).group(1))


def validate_pair(first, second):
    """Require distinct emulator serials first and second. Reject all other targets."""
    if first == second or any(not re.fullmatch(r'emulator-[0-9]{4,5}', s) for s in (first, second)):
        raise ValueError('Two distinct emulator targets required')


def check_archive(sample, expected):
    """Reject an archive sample with anything except expected unique verified records."""
    if sample['indexed'] != str(expected) or any(
        sample[key] != '0' for key in ('duplicates', 'conflicts', 'rejected', 'incomplete')
    ):
        raise RuntimeError('Unexpected archive counts')


def identity(executable, second):
    """Return the public account ID and contact card for fixture second via executable."""
    with Client(executable) as api:
        profile = api.call('account.restore', words=fixture(second))
        return profile['accountId'], api.call('account.getContactCard')['card']


def wait_for(check, seconds=100):
    """Wait for check to succeed within seconds. Return monotonic completion time."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if check():
            return time.monotonic()
        time.sleep(0.1)
    raise RuntimeError('Timed out waiting for expected archive state')


def start_hub(api, root):
    """Open a synthetic archive under root with api and return the emulator host endpoint."""
    api.call('account.register', nickname='Archive')
    api.call('account.confirmRecoveryPhrase')
    api.call('archive.open', root=str(Path(root).resolve()))
    local = api.call('network.start')['addresses'][0]
    if not local.startswith('/ip4/127.0.0.1/tcp/'):
        raise RuntimeError('Expected a loopback listener')
    return local.replace('/ip4/127.0.0.1/', '/ip4/10.0.2.2/')


def count(api):
    """Return the number of verified blocks held by the archive api."""
    return int(api.call('archive.status')['indexed'])


def connected(api):
    """Return the live connection count of the archive api."""
    return int(api.call('network.status')['peers'])


def reconnect(phone, api, account):
    """Queue a message to account offline. Return route, time to reach api in ms and observed peer loss on phone."""
    try:
        phone.radios(False, False)
        wait_for(phone.offline, seconds=20)
        phone.press('Back')
        phone.thread(account)
        phone.send('Sample3')
        dropped = connected(api) == 0
        if count(api) != 1 or not phone.offline():
            raise RuntimeError('Cannot confirm offline state')
        print('Second record pending offline', flush=True)
        started = time.monotonic()
        phone.radios(False, True)
        mobile = phone.has_mobile_route()
        if not mobile:
            started = time.monotonic()
            phone.radios(True, True)
        back = wait_for(lambda: count(api) == 2)
        route = 'CELLULAR' if mobile else 'WIFI'
        if phone.transport() != route:
            raise RuntimeError('Unconfirmed transport')
        return route, round((back - started) * 1000), dropped
    finally:
        phone.radios(True, True)


def exercise(connect, executable, api, root):
    """Use connect to alternate emulators. Return measurements from executable and the api archive under root."""
    first = connect(0)
    first_level = first.battery()
    first_id, first_card = identity(executable, False)
    second_id, second_card = identity(executable, True)
    endpoint = start_hub(api, root)
    print('Preparing first disposable device', flush=True)
    first.restore(False)
    first.add_contact(second_card)
    first.thread(second_id)
    first.send('Sample1', 'Robin')
    check_archive(api.call('archive.status'), 0)
    print('First device saved offline', flush=True)
    first_at = first.start_network(endpoint)
    uploaded = wait_for(lambda: count(api) == 1)
    check_archive(api.call('archive.status'), 1)
    print('Archive accepted one record', flush=True)
    route, elapsed, dropped = reconnect(first, api, second_id)
    check_archive(api.call('archive.status'), 2)
    print('Reconnected via', route, flush=True)
    first.stop()
    wait_for(lambda: connected(api) == 0)
    print('First device offline, preparing second device', flush=True)
    second = connect(1)
    second_level = second.battery()
    second.restore(True)
    second.add_contact(first_card)
    second_at = second.start_network(endpoint)
    wait_for(lambda: connected(api) == 1)
    second.press('Back')
    second.thread(first_id)
    second.find('Sample1')
    second.find('Sample3')
    received = time.monotonic()
    print('Second device displayed both records', flush=True)
    second.send('Sample2', 'Casey')
    wait_for(lambda: count(api) == 3)
    check_archive(api.call('archive.status'), 3)
    second_end = second.battery()
    second.stop()
    wait_for(lambda: connected(api) == 0)
    print('Second device offline, resuming first device', flush=True)
    first = connect(0)
    first.open()
    first.find('Chats')
    return_at = first.start_network(endpoint)
    wait_for(lambda: connected(api) == 1)
    first.press('Back')
    first.thread(second_id)
    first.find('Sample2')
    finished = time.monotonic()
    first.find('Sample1')
    first.find('Sample3')
    print('First device displayed reply and history', flush=True)
    first_end = first.battery()
    stats = api.call('network.statistics')
    if api.call('conversations.list'):
        raise RuntimeError('Archive should not have a readable conversation')
    first.stop()
    wait_for(lambda: connected(api) == 0)
    api.call('archive.close')
    scan = api.call('archive.open', root=str(Path(root).resolve()))
    check_archive(scan, 3)
    return {
        'uploadMs': round((uploaded - first_at) * 1000),
        'catchUpMs': elapsed, 'route': route, 'peerDropped': dropped,
        'secondDisplayMs': round((received - second_at) * 1000),
        'replyDisplayMs': round((finished - return_at) * 1000),
        'blocks': int(scan['indexed']), 'duplicates': int(scan['duplicates']),
        'receivedBytes': int(stats['receivedBytes']), 'sentBytes': int(stats['sentBytes']),
        'batteryBefore': [first_level, second_level],
        'batteryAfter': [first_end, second_end],
    }


def main():
    """Parse explicit disposable targets, run the exercise and print only aggregate measurements."""
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument('--adb', type=Path, required=True)
    args.add_argument('--api', type=Path, required=True)
    args.add_argument('--version', required=True)
    args.add_argument('--disposable', nargs=2, required=True, metavar=('FIRST', 'SECOND'))
    args.add_argument('--staggered', action='store_true', help='Pause before each emulator switch')
    options = args.parse_args()
    validate_pair(*options.disposable)
    active = None

    def connect(index):
        """Return the validated emulator at index. In staggered mode wait for the operator on each switch."""
        nonlocal active
        switching = active is not None
        active = None
        serial = options.disposable[index]
        if switching and options.staggered:
            print('Switch to ' + serial + ' and press Enter when ready', flush=True)
            input()
        active = Phone(options.adb, serial, options.version)
        return active

    with tempfile.TemporaryDirectory() as root:
        with Client(options.api) as api:
            try:
                result = exercise(connect, options.api, api, root)
            finally:
                if active is not None:
                    active.stop()
    print(json.dumps(result, sort_keys=True))


if __name__ == '__main__':
    main()
