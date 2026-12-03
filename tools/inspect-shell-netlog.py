"""Show loopback asset timing and socket IDs without printing HTTP headers or bodies."""
import argparse
import collections
import json
import re
from pathlib import Path
from urllib.parse import urlsplit


def inspect(file, port, asset):
    trace = json.loads(file.read_text(encoding='utf-8'))
    names = {number: name for name, number in trace['constants']['logEventTypes'].items()}
    by_source = collections.defaultdict(list)
    paths = {}
    for event in trace['events']:
        source = event['source']['id']
        by_source[source].append(event)
        params = event.get('params', {})
        if names[event['type']] == 'URL_REQUEST_START_JOB' and event['phase'] == 1:
            u = urlsplit(params.get('url', ''))
            if params.get('method') == 'GET' and u.netloc == f'127.0.0.1:{port}':
                paths[source] = u.path
    results = []
    for source, path in paths.items():
        if asset and asset != path:
            continue
        events = by_source[source]
        request = next((event for event in events if names[event['type']] == 'HTTP_TRANSACTION_SEND_REQUEST_HEADERS'), None)
        response = next((event for event in events if names[event['type']] == 'HTTP_TRANSACTION_READ_RESPONSE_HEADERS'), None)
        end = next((event for event in reversed(events) if names[event['type']] == 'REQUEST_ALIVE' and event['phase'] == 2), events[-1])
        if not asset and (response or int(end['time']) - int(events[0]['time']) < 4000):
            continue
        dep = next((event['params']['source_dependency']['id'] for event in reversed(events)
                    if names[event['type']] == 'HTTP_STREAM_REQUEST_BOUND_TO_JOB'), None)
        socket = next((event['params']['source_dependency']['id'] for event in by_source[dep]
                       if names[event['type']] == 'SOCKET_POOL_BOUND_TO_SOCKET'), None)
        local_address = next((event['params']['local_address'] for event in by_source[socket]
                              if names[event['type']] == 'TCP_CONNECT' and 'local_address' in event.get('params', {})), None)
        errors = [event['params']['net_error'] for event in events if 'net_error' in event.get('params', {})
                  and not names[event['type']].startswith('HTTP_CACHE_')]
        # These are socket observations in this request's time window, not payload bytes
        # attributable exclusively to this request (the connection can be reused).
        start_ms = int((request or events[0])['time'])
        stop_ms = int(end['time'])
        socket_events = [event for event in by_source[socket]
                         if start_ms <= int(event['time']) <= stop_ms]
        def bytes_in_window(event_type):
            if socket is None:
                return None
            return sum(event.get('params', {}).get('byte_count', 0) for event in socket_events
                       if names[event['type']] == event_type)
        results.append(dict(path=path, source=source, socket=socket, local_address=local_address,
                            socket_bytes_sent_in_window=bytes_in_window('SOCKET_BYTES_SENT'),
                            socket_bytes_received_in_window=bytes_in_window('SOCKET_BYTES_RECEIVED'),
                            reused=any(names[event['type']] == 'SOCKET_POOL_REUSED_AN_EXISTING_SOCKET' for event in by_source[dep]),
                            sent_headers=bool(request), received_headers=bool(response),
                            elapsed_ms=int(end['time']) - int(events[0]['time']), errors=errors))
    return results


def server_requests(file):
    result = collections.defaultdict(list)
    receipt = re.compile(r'^\[test-http\] (start|end) port=(\d+) path=(\S+)(?: status=(\d+) us=(\d+) write=(true|false))?$')
    with file.open(encoding='utf-8', errors='replace') as trace:
        for line in trace:
            match = receipt.fullmatch(line.rstrip())
            if match:
                phase, port, path, status, us, wrote = match.groups()
                result[(int(port), path)].append(dict(phase=phase, status=int(status) if status else None,
                                                      duration_us=int(us) if us else None, write=wrote))
    return result


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('netlog', type=Path)
    p.add_argument('port', type=int)
    p.add_argument('--asset', help='Exact loopback request path; otherwise show only stalled or aborted requests')
    p.add_argument('--server-log', type=Path, help='Synthetic test log with [test-http] receipts')
    args = p.parse_args()
    server = server_requests(args.server_log) if args.server_log else None
    for row in inspect(args.netlog, args.port, args.asset):
        if server is not None and row['local_address']:
            port = int(row['local_address'].rsplit(':', 1)[1])
            row['matching_server_events'] = server[(port, row['path'])]
        print(json.dumps(row, ensure_ascii=True))
