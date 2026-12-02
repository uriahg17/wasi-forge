pub fn smoke() {
    let _ = http::StatusCode::OK;
    let _ = bytes::Bytes::new();
    let _ = cookie::Cookie::new("ep_session", "tok");
    let _ = ammonia::clean("<script>x</script><p>ok</p>");
    let _ = mail_parser::MessageParser::default().parse(b"Subject: hi\r\n\r\nbody");
    let _ = mail_builder::MessageBuilder::new().subject("hi");
    let _ = sea_query::Query::select();
}
