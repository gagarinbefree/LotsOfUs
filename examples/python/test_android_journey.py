"""Contract tests for the disposable Android journey and archive measurements."""

import unittest
from unittest.mock import Mock, call, patch

from android_journey import Phone, check_archive, reconnect, validate_pair


class JourneyTest(unittest.TestCase):
    """Reject physical targets, repeated emulator IDs and inconsistent archive results."""

    def test_isolation(self):
        """Require distinct emulator IDs before issuing any Android command."""
        with patch.object(Phone, 'run', side_effect=AssertionError('unexpected command')):
            for first, second in [('usb', 'emulator-5554'), ('emulator-5554', 'emulator-5554'),
                                  ('emulator-5554', 'usb')]:
                with self.assertRaises(ValueError):
                    validate_pair(first, second)
            validate_pair('emulator-5554', 'emulator-5556')

    def test_handover(self):
        """Measure actual replication and distinguish Wi-Fi from cellular even with stale peer counts."""
        for mobile in (False, True):
            phone = Mock()
            phone.has_mobile_route.return_value = mobile
            phone.transport.return_value = 'CELLULAR' if mobile else 'WIFI'
            api = Mock()
            api.call.side_effect = [{'peers': 1}, {'indexed': '1'}, {'indexed': '2'}]
            route, elapsed, dropped = reconnect(phone, api, 'peer')
            self.assertEqual(route, 'CELLULAR' if mobile else 'WIFI')
            self.assertFalse(dropped)
            self.assertGreaterEqual(elapsed, 0)
            self.assertEqual(api.call.call_args_list, [call('network.status'), call('archive.status'),
                                                       call('archive.status')])
            self.assertEqual(phone.radios.call_args_list[-1], call(True, True))

    def test_no_outage(self):
        """Reject immediate replication while supposedly offline and restore both radios."""
        phone = Mock()
        api = Mock()
        api.call.side_effect = [{'peers': 0}, {'indexed': '2'}]
        with self.assertRaises(RuntimeError):
            reconnect(phone, api, 'peer')
        self.assertEqual(phone.radios.call_args_list, [call(False, False), call(True, True)])

    def test_restore_retry(self):
        """Retry an interrupted fixture entry once before persistence. Remember one device only."""
        device = Mock(spec=Phone)
        device.enter_fixture.side_effect = [False, True]
        Phone.restore(device, True)
        self.assertEqual(device.enter_fixture.call_args_list, [call(True), call(True)])
        device.press.assert_called_once_with('Remember this device', scroll=True)
        device.reset_mock()
        device.enter_fixture.side_effect = [False, False]
        with self.assertRaises(RuntimeError):
            Phone.restore(device, False)
        device.press.assert_not_called()

    def test_transport(self):
        """Refuse empty diagnostics and require the active Android network to match the claimed radio."""
        device = object.__new__(Phone)
        with patch.object(device, 'run', return_value='') as status:
            self.assertFalse(device.offline())
            status.return_value = 'Active default network: none'
            self.assertTrue(device.offline())
            status.return_value = ('Active default network: 102\n'
                                   '  NetworkAgentInfo{network{101} Transports: CELLULAR}\n'
                                   '  NetworkAgentInfo{network{102} Transports: WIFI}')
            self.assertFalse(device.offline())
            self.assertEqual(device.transport(), 'WIFI')

    def test_totals(self):
        """Accept only the expected record count with no duplicate or damaged frames."""
        sample = dict(indexed='2', duplicates='0', conflicts='0', rejected='0', incomplete='0')
        check_archive(sample, 2)
        for key in sample:
            with self.assertRaises(RuntimeError):
                check_archive({**sample, key: '1'}, 2)


if __name__ == '__main__':
    unittest.main()
