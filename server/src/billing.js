'use strict';
// Stripe subscription: Checkout to start, the Customer Portal to manage, and a
// webhook to keep each account's status in sync. If Stripe isn't configured the
// server runs in bypass mode (dev only) and treats every account as subscribed.
const Stripe = require('stripe');

function makeBilling(config, store) {
  const stripe = config.stripe.secret ? new Stripe(config.stripe.secret) : null;

  async function ensureCustomer(user) {
    let customer = store.getSub(user.id)?.stripeCustomer;
    if (customer) return customer;
    const c = await stripe.customers.create({ email: user.email, metadata: { userId: user.id } });
    store.setSub(user.id, { stripeCustomer: c.id });
    return c.id;
  }

  async function checkout(user) {
    if (!stripe) throw new Error('Billing is not configured on this server.');
    if (!config.stripe.priceId) throw new Error('No STRIPE_PRICE_ID configured.');
    const customer = await ensureCustomer(user);
    const session = await stripe.checkout.sessions.create({
      mode: 'subscription',
      customer,
      line_items: [{ price: config.stripe.priceId, quantity: 1 }],
      success_url: config.stripe.successUrl,
      cancel_url: config.stripe.cancelUrl,
      allow_promotion_codes: true
    });
    return session.url;
  }

  async function portal(user) {
    if (!stripe) throw new Error('Billing is not configured on this server.');
    const customer = store.getSub(user.id)?.stripeCustomer;
    if (!customer) throw new Error('No billing account yet — subscribe first.');
    const session = await stripe.billingPortal.sessions.create({ customer, return_url: config.stripe.portalReturn });
    return session.url;
  }

  // Verify and apply a Stripe webhook. rawBody must be the exact bytes Stripe sent.
  function handleWebhook(rawBody, signature) {
    if (!stripe) throw new Error('Billing is not configured.');
    const event = stripe.webhooks.constructEvent(rawBody, signature, config.stripe.webhookSecret);
    const obj = event.data.object;
    if (event.type.startsWith('customer.subscription')) {
      const user = store.findUserByCustomer(obj.customer);
      if (user) store.setSub(user.id, { status: obj.status, stripeSub: obj.id, periodEnd: obj.current_period_end });
    } else if (event.type === 'checkout.session.completed') {
      const user = store.findUserByCustomer(obj.customer);
      if (user) store.setSub(user.id, { status: 'active', stripeSub: obj.subscription });
    }
    return event.type;
  }

  // Is this user allowed to use the AI proxy right now?
  function isActive(user) {
    if (config.bypassBilling) return true;
    const sub = store.getSub(user.id);
    return Boolean(sub && ['active', 'trialing'].includes(sub.status));
  }

  return { checkout, portal, handleWebhook, isActive, enabled: Boolean(stripe) };
}

module.exports = { makeBilling };
