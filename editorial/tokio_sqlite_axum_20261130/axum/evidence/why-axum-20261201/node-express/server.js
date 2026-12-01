const express = require('express');
const app = express();
app.get('/api/hello', (req, res) => res.json({ message: 'hello' }));
app.listen(3002, '127.0.0.1');
