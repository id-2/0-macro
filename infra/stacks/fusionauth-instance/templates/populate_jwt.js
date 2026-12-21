// Using the user and registration parameters add additional values to the jwt object.
function populate(jwt, user, _registration) {
  jwt.fusion_user_id = user.id;
  jwt.email = user.email;

  var response = fetch('{{AUTH_SERVICE_URL}}/webhooks/user/jwt', {
    method: 'POST',
    headers: {
     'x-internal-auth-key': '{{INTERNAL_SECRET}}',
     'Content-Type': 'application/json'
    },
    body: JSON.stringify({
      email: user.email
    })
  });

    if (response.status === 200) {
    var jsonResponse = JSON.parse(response.body);
    jwt.rox_user_id = jsonResponse.user_id;

    if (jsonResponse.root_rox_id) {
      jwt.root_rox_id = jsonResponse.root_rox_id;
    }

    if(jsonResponse.organization_id){
      jwt.rox_organization_id = jsonResponse.organization_id;
    }

    /* Generation 0 is falsy, so check for null/undefined instead of truthiness:
       a token minted after a restore must carry the new generation. */
    if (jsonResponse.access_generation !== undefined && jsonResponse.access_generation !== null) {
      jwt.access_generation = jsonResponse.access_generation;
    }
  } else {
    throw new Error('unable to get user info for jwt');
  }
}
