'use strict';
// Email+password accounts and signed session tokens (JWT). Passwords are hashed
// with scrypt (built into Node, no native dependency). The session token is what
// Pip stores as the "Pip Cloud" provider's API key.
const crypto = require('node:crypto');
const { randomUUID } = require('node:crypto');
const { SignJWT, jwtVerify } = require('jose');

function makeAuth(config, store) {
  const secret = new TextEncoder().encode(config.jwtSecret);

  const hashPassword = (pw) => {
    const salt = crypto.randomBytes(16);
    const dk = crypto.scryptSync(String(pw), salt, 32);
    return `s1$${salt.toString('hex')}$${dk.toString('hex')}`;
  };
  const verifyPassword = (pw, stored) => {
    try {
      const [, saltHex, hashHex] = String(stored).split('$');
      const dk = crypto.scryptSync(String(pw), Buffer.from(saltHex, 'hex'), 32);
      return crypto.timingSafeEqual(dk, Buffer.from(hashHex, 'hex'));
    } catch { return false; }
  };

  const signSession = (userId) => new SignJWT({ sub: userId })
    .setProtectedHeader({ alg: 'HS256' })
    .setIssuedAt()
    .setExpirationTime('30d')
    .sign(secret);

  const verifySession = async (token) => {
    const { payload } = await jwtVerify(token, secret);
    return payload.sub;
  };

  const validEmail = (e) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(String(e || ''));

  async function register(email, password) {
    if (!config.allowSignup) throw new Error('Sign-ups are closed.');
    if (!validEmail(email)) throw new Error('Enter a valid email.');
    if (String(password || '').length < 8) throw new Error('Password must be at least 8 characters.');
    if (store.getUserByEmail(email)) throw new Error('An account with that email already exists.');
    const user = { id: randomUUID(), email: String(email).toLowerCase(), pwHash: hashPassword(password), created: Date.now() };
    store.createUser(user);
    return { user, token: await signSession(user.id) };
  }

  async function login(email, password) {
    const user = store.getUserByEmail(email);
    if (!user || !verifyPassword(password, user.pwHash)) throw new Error('Wrong email or password.');
    return { user, token: await signSession(user.id) };
  }

  // Hono middleware: require a valid Bearer session, attach the user to the context.
  async function requireAuth(c, next) {
    const token = String(c.req.header('authorization') || '').replace(/^Bearer\s+/i, '').trim();
    if (!token) return c.json({ error: { message: 'Sign in to Pip Cloud first.' } }, 401);
    let userId;
    try { userId = await verifySession(token); }
    catch { return c.json({ error: { message: 'Your session expired — sign in again.' } }, 401); }
    const user = store.getUser(userId);
    if (!user) return c.json({ error: { message: 'Account not found.' } }, 401);
    c.set('user', user);
    return next();
  }

  return { register, login, requireAuth, signSession, verifySession };
}

module.exports = { makeAuth };
