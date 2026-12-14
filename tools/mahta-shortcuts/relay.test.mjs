import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const code = readFileSync(new URL('./relay.js', import.meta.url), 'utf8');
const calls = (mode, withBridge = true) => {
    const out = [];
    const window = {
        LUMEN_SHORTCUT: mode,
        location: {search: '?command=ignored'},
        setTimeout: () => 1,
        clearTimeout: () => {},
        close: () => out.push('closed')
    };
    if (withBridge) window.PalmServiceBridge = function () {
        this.call = (uri, json) => {
            out.push([uri, JSON.parse(json)]);
            this.onservicecallback();
            this.onservicecallback();
        };
    };
    vm.runInNewContext(code, {window});
    return out;
};
for (const [mode, script] of [['settings', 'gear.sh'], ['home', 'home.sh']]) {
    assert.deepEqual(calls(mode), [
        ['luna://org.webosbrew.hbchannel.service/exec', {command: 'sh /var/lib/homehook/' + script}],
        'closed'
    ]);
}
assert.deepEqual(calls('guide'), ['closed']);
assert.deepEqual(calls('settings', false), ['closed']);
console.log('Both shortcuts use only their existing fixed Lumen route and then close.');
