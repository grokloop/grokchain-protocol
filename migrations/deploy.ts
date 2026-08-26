// Migrations run on `anchor deploy`.
// Program id is local-only. A deploy is not a product claim.

const anchor = require("@coral-xyz/anchor");

module.exports = async function (provider) {
  anchor.setProvider(provider);
};
