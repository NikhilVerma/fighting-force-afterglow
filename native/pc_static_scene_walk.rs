//! Static-row loop0043B194..0043B1CA, separated from actor/prefix/tail phases.
//! The source reloads the count AFTER a nonnull callback; null rows cannot
//! execute a callback or change it synchronously.
pub trait StaticSceneHost{
    fn live_count(&self)->Result<usize,String>;
    ///Return true only when a nonnull callback was invoked (including an
    ///explicit empty callback). Select the current row/model at this turn.
    fn dispatch(&mut self,slot:usize)->Result<bool,String>;
}
pub fn advance(host:&mut impl StaticSceneHost)->Result<usize,String>{
    let mut count=host.live_count()?;let mut cursor=0;
    while cursor<count{
        if host.dispatch(cursor)?{count=host.live_count()?;}
        cursor+=1;
    }
    Ok(cursor)
}
