"""Loopback-only API fixture for the desktop smoke test; no production access."""
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit

INFO = {'product': 'Downtify', 'name': 'Desktop fixture', 'server_id': 'fixture',
        'api_version': 1, 'version': '3.14.0', 'capabilities': {'pairing': True}}
TOKEN = 'fixture-device-token'


class Handler(BaseHTTPRequestHandler):
    def json(self, payload, status=200):
        encoded = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(encoded)))
        self.end_headers()
        self.wfile.write(encoded)

    def do_GET(self):
        path = urlsplit(self.path).path
        if path == '/api/server/info':
            return self.json(INFO)
        if self.headers.get('Authorization') != f'Bearer {TOKEN}':
            return self.json({'detail': 'unauthorized'}, 401)
        response = {
            '/api/auth/status': {'signed_in': True, 'user': {'username': 'fixture'}},
            '/api/v1/library': {'cursor': 1, 'full': True, 'tracks': []},
            '/api/v1/playlists': [],
            '/api/v1/likes': {'track_ids': []},
        }.get(path)
        self.json(response, 200 if response is not None else 404)

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get('Content-Length', 0))) or b'{}')
        if self.path != '/api/auth/pair':
            return self.json({'detail': 'not found'}, 404)
        if body.get('code') != 'TEST-1234' or body.get('platform') != 'linux':
            return self.json({'detail': 'expected fixture code and Linux platform'}, 400)
        return self.json({'token': TOKEN, 'device': {'id': 'fixture-desktop', 'name': 'Desktop'},
                          'server': INFO, 'user': {'username': 'fixture'}})


if __name__ == '__main__':
    ThreadingHTTPServer(('127.0.0.1', 18453), Handler).serve_forever()
